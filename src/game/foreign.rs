//! Чужая провинция и держава: нижняя панель оригинала `enemy_realm.in2` / `enemy_kingdom.in2`
//! (0, 595, 800 × 173) и свитки над ней (0, 364, 394 × 286) — `enemy_stats_econ`, `enemy_roumors`,
//! `enemy_stances`.
//!
//! Щелчок по чужому городу открывает провинцию (риск мятежа, особенности, выход ресурсов), щелчок по
//! гербу переключает на державу и обратно: король с титулом, возрастом и нравом, отношения, договоры,
//! кнопки «Экономика», «Слухи», «Дипломатический статус»; портрет короля — аудиенция (`diplomacy.rs`).
//! Картинки — `web/prepare_foreign_assets.py`.

use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::court::KnightTablesRes;
use super::diplomacy::DiploUi;
use super::family::FamilyTablesRes;
use super::load::{GameData, Session};
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, BitmapText, Fonts};
use super::town::TownTexts;
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind, Z_TOOLTIP, Z_WINDOW};
use crate::data::politmap::ProvinceId;
use crate::data::screens::IRect;
use crate::data::world::AtlasGrid;
use crate::sim::diplomacy::{DiplTables, REL_MAX, REL_MIN};
use crate::sim::family::FamilyTables;
use crate::sim::tables::Feature;
use crate::sim::{SimTables, SimWorld};
use crate::view::virtual_to_world;

/// Панель и свиток на экране.
const PANEL: IRect = IRect::new(0, 595, 800, 173);
const SCROLL: IRect = IRect::new(0, 364, 394, 286);
/// `[close]` свитков 342,25,24×32.
const CLOSE: IRect = IRect::new(342, 25, 24, 32);
/// Гербов в строке свитка «Дипломатический статус» до стрелок (x 30…315).
const SHIELDS_ROW: usize = 9;
const TIP_W: f32 = 340.0;
/// Как часто обновлять числа открытой панели, с.
const REFRESH_S: f32 = 0.5;

const LIGHT: Color = Color::srgb(230.0 / 255.0, 210.0 / 255.0, 145.0 / 255.0);
const TITLE: Color = Color::srgb(85.0 / 255.0, 25.0 / 255.0, 10.0 / 255.0);
const INK: Color = Color::srgb(55.0 / 255.0, 30.0 / 255.0, 20.0 / 255.0);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
/// Тень тёмных надписей на камне: светлая, как у `BL_DRAWSHADOW` этих кнопок.
const PALE: Color = Color::srgba(0.75, 0.75, 0.72, 0.55);

const ART: [&str; 22] = [
    "realm_back",
    "kingdom_back",
    "plaque",
    "king_frame",
    "but_economy",
    "but_rumours",
    "but_policy",
    "marriage",
    "war_peace",
    "trade",
    "nap",
    "alliance",
    "rel_bar",
    "rel_pointer",
    "close",
    "scroll",
    "separator",
    "arrow_l",
    "arrow_r",
    "coin",
    "faiths",
    "faiths_title",
];

#[derive(Resource)]
struct ForeignArt {
    ui: Vec<Handle<Image>>,
    shields_big: Handle<Image>,
    shields_small: Handle<Image>,
    portraits: Handle<Image>,
    features: Handle<Image>,
}

impl ForeignArt {
    fn get(&self, name: &str) -> Handle<Image> {
        let i = ART.iter().position(|a| *a == name);
        i.map(|i| self.ui[i].clone()).unwrap_or_default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scroll {
    Economy,
    Rumours,
    Stances,
}

/// Что показывает панель.
#[derive(Resource, Default, Debug, Clone, PartialEq)]
pub struct ForeignUi {
    /// Держава вместо провинции (щелчок по гербу).
    kingdom: bool,
    scroll: Option<Scroll>,
    /// Номер слуха; страницы трёх строк гербов.
    rumour: usize,
    pages: [usize; 3],
}

impl ForeignUi {
    /// Открыть заново: провинция (стратегический вид) или держава (политический).
    pub fn reset(&mut self, kingdom: bool) {
        *self = Self {
            kingdom,
            ..default()
        };
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Tip,
    Swap,
    Audience,
    Scroll(Scroll),
    CloseScroll,
    Rumour(i32),
    Page(usize, i32),
    Kingdom(usize),
}

#[derive(Clone, Debug)]
struct Hit {
    rect: IRect,
    act: Act,
    tip: String,
}

/// Области окна: свиток лежит под панелью, поэтому панель проверяется первой.
#[derive(Resource, Default)]
struct Hits {
    panel: Vec<Hit>,
    scroll: Vec<Hit>,
}

impl Hits {
    fn at(&self, v: Vec2) -> Option<&Hit> {
        self.panel
            .iter()
            .chain(&self.scroll)
            .find(|h| h.rect.contains(v.x, v.y))
    }
}

#[derive(Component)]
struct Content(WinKind);

#[derive(Component)]
struct ForeignTip;

#[derive(Component)]
struct ForeignTipBack;

pub struct ForeignPlugin;

impl Plugin for ForeignPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ForeignUi>()
            .init_resource::<Hits>()
            .add_systems(Startup, spawn)
            .add_systems(
                Update,
                (input, sync, rebuild, tooltip)
                    .chain()
                    .after(super::map::map_input)
                    .before(super::ui::refresh_windows),
            );
    }
}

fn spawn(mut commands: Commands, assets: Res<AssetServer>) {
    let img = |path: String| -> Handle<Image> {
        assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
            .load(path)
    };
    commands.insert_resource(ForeignArt {
        ui: ART
            .iter()
            .map(|n| img(format!("ui/foreign/{n}.png")))
            .collect(),
        shields_big: img("ui/shields_big.png".into()),
        shields_small: img("ui/shields_small.png".into()),
        portraits: img("ui/court/portraits_large.png".into()),
        features: img("ui/town/features.png".into()),
    });
    let z = Z_WINDOW + 2.0 * WinKind::ALL.len() as f32;
    // свиток — под лентой панели, как в оригинале
    for (kind, rect, z) in [
        (WinKind::Foreign, PANEL, z + 1.5),
        (WinKind::ForeignScroll, SCROLL, z),
    ] {
        let root = commands
            .spawn((
                UiWindow {
                    kind,
                    rect,
                    close: None,
                },
                Transform::from_translation(
                    virtual_to_world(Vec2::new(rect.x as f32, rect.y as f32)).extend(z),
                ),
                Visibility::Hidden,
            ))
            .id();
        commands.spawn((
            ChildOf(root),
            Content(kind),
            Transform::default(),
            Visibility::Inherited,
        ));
    }
    let tip = commands
        .spawn((
            ForeignTip,
            Transform::from_xyz(0.0, 0.0, Z_TOOLTIP + 1.0),
            Visibility::Hidden,
        ))
        .id();
    commands.spawn((
        ChildOf(tip),
        ForeignTipBack,
        Sprite::from_color(Color::srgba(0.08, 0.07, 0.05, 0.93), Vec2::ONE),
        Anchor::TOP_LEFT,
        Transform::from_xyz(-5.0, 4.0, 0.0),
    ));
    commands.spawn((
        ChildOf(tip),
        BitmapText::new("", "mon_cor_14")
            .color(GOLD)
            .shadow(Color::BLACK)
            .width(TIP_W),
        Transform::from_xyz(0.0, 0.0, 0.1),
    ));
}

// ---------------------------------------------------------------------------------------------
// ввод
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn input(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    hits: Res<Hits>,
    world: Option<Res<SimWorldRes>>,
    session: Option<ResMut<Session>>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<ForeignUi>,
    mut diplo: ResMut<DiploUi>,
) {
    if !buttons.just_pressed(MouseButton::Left) || !open.is_open(WinKind::Foreign) {
        return;
    }
    let (Some(world), Some(mut session)) = (world, session) else {
        return;
    };
    let Some(act) = pointer.cursor.and_then(|v| hits.at(v)).map(|h| h.act) else {
        return;
    };
    match act {
        Act::Tip => {}
        Act::Swap => {
            ui.kingdom = !ui.kingdom;
            ui.scroll = None;
        }
        Act::Audience => {
            diplo.aim(owner_of(&world, &session));
            open.open(WinKind::Diplomacy);
        }
        Act::Scroll(s) => {
            // повторное нажатие закрывает свиток
            ui.scroll = (ui.scroll != Some(s)).then_some(s);
            ui.rumour = 0;
            ui.pages = [0; 3];
            if ui.scroll.is_some() {
                open.open(WinKind::ForeignScroll);
            }
        }
        Act::CloseScroll => ui.scroll = None,
        Act::Rumour(d) => ui.rumour = ui.rumour.saturating_add_signed(d as isize),
        Act::Page(row, d) => ui.pages[row] = ui.pages[row].saturating_add_signed(d as isize),
        Act::Kingdom(k) => {
            if Some(k) != world.player
                && let Some(cap) = world.kingdoms[k]
                    .capital
                    .or(world.kingdoms[k].provinces.first().copied())
            {
                session.selected = Some(cap);
                ui.reset(true);
            }
        }
    }
}

/// Живой владелец выбранной провинции.
fn owner_of(w: &SimWorld, session: &Session) -> Option<usize> {
    w.province(session.selected?)?.owner
}

/// Панель и свиток живут вместе; провинция стала своей или ничьей — панель закрывается.
fn sync(
    world: Option<Res<SimWorldRes>>,
    session: Option<Res<Session>>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<ForeignUi>,
) {
    let foreign = match (&world, &session) {
        (Some(w), Some(s)) => owner_of(w, s).is_some_and(|k| Some(k) != w.player),
        _ => false,
    };
    if open.is_open(WinKind::Foreign) && !foreign {
        open.close(WinKind::Foreign);
    }
    let shown = open.is_open(WinKind::Foreign) && open.is_open(WinKind::ForeignScroll);
    if ui.scroll.is_some() && !shown {
        ui.scroll = None;
    }
    if ui.scroll.is_none() && open.is_open(WinKind::ForeignScroll) {
        open.close(WinKind::ForeignScroll);
    }
}

// ---------------------------------------------------------------------------------------------
// рисование
// ---------------------------------------------------------------------------------------------

struct Pen<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    fonts: &'a Fonts,
    art: &'a ForeignArt,
    parent: Entity,
    origin: IRect,
    cursor: Option<Vec2>,
    hits: Vec<Hit>,
}

impl Pen<'_, '_, '_> {
    fn image(&mut self, img: Handle<Image>, src: Option<IRect>, x: i32, y: i32, z: f32) {
        self.commands.spawn((
            ChildOf(self.parent),
            Sprite {
                image: img,
                rect: src.map(|r| {
                    Rect::new(
                        r.x as f32,
                        r.y as f32,
                        (r.x + r.w) as f32,
                        (r.y + r.h) as f32,
                    )
                }),
                ..default()
            },
            Anchor::TOP_LEFT,
            Transform::from_xyz(x as f32, -y as f32, z),
        ));
    }

    fn ui(&mut self, name: &str, x: i32, y: i32, z: f32) {
        let img = self.art.get(name);
        self.image(img, None, x, y, z);
    }

    /// Надпись по центру прямоугольника контрола.
    fn label(&mut self, s: impl Into<String>, font: &str, color: Color, shadow: Color, r: IRect) {
        let y = r.y as f32 + (r.h as f32 - self.fonts.height(font)) / 2.0;
        self.commands.spawn((
            ChildOf(self.parent),
            BitmapText::new(s, font)
                .color(color)
                .shadow(shadow)
                .align(Align::Center)
                .width(r.w as f32),
            Transform::from_xyz(r.x as f32, -y.round(), 0.6),
        ));
    }

    /// Чернила на свитке, с переносом по ширине.
    fn ink(&mut self, s: impl Into<String>, color: Color, x: i32, y: i32, w: i32) {
        self.commands.spawn((
            ChildOf(self.parent),
            BitmapText::new(s, "mon_cor_14")
                .color(color)
                .width(w as f32),
            Transform::from_xyz(x as f32, -y as f32, 0.6),
        ));
    }

    fn hit(&mut self, r: IRect, act: Act, tip: impl Into<String>) {
        self.hits.push(Hit {
            rect: r.offset(self.origin.x, self.origin.y),
            act,
            tip: tip.into(),
        });
    }

    fn hovered(&self, r: IRect) -> bool {
        let r = r.offset(self.origin.x, self.origin.y);
        self.cursor.is_some_and(|v| r.contains(v.x, v.y))
    }

    /// Кнопка из кадров в ряд: N, R, S(, D).
    fn button(&mut self, name: &str, r: IRect, on: bool, act: Act, tip: &str) {
        let frame = if on {
            2
        } else if self.hovered(r) {
            1
        } else {
            0
        };
        let img = self.art.get(name);
        self.image(
            img,
            Some(IRect::new(frame * r.w, 0, r.w, r.h)),
            r.x,
            r.y,
            0.5,
        );
        self.hit(r, act, tip);
    }

    fn shield(&mut self, cx: &Cx, k: usize, big: bool, x: i32, y: i32) {
        let atlas = cx.data.world.shield_atlas;
        let (img, g): (_, AtlasGrid) = if big {
            (self.art.shields_big.clone(), atlas.big)
        } else {
            (self.art.shields_small.clone(), atlas.small)
        };
        let setup = cx.data.world.period(cx.w.period);
        let Some(i) = setup.kingdoms.get(k).map(|x| x.shield as u32) else {
            return;
        };
        let (cw, ch) = (g.cell[0] as i32, g.cell[1] as i32);
        let src = IRect::new((i % g.cols) as i32 * cw, (i / g.cols) as i32 * ch, cw, ch);
        self.image(img, Some(src), x, y, 0.4);
    }
}

/// Данные панели.
struct Cx<'a> {
    w: &'a SimWorld,
    t: &'a SimTables,
    ft: &'a FamilyTables,
    kt: &'a KnightTablesRes,
    data: &'a GameData,
    towns: &'a TownTexts,
    me: usize,
    /// Держава, о которой панель.
    k: usize,
    pid: ProvinceId,
}

impl Cx<'_> {
    fn kingdom(&self, k: usize, case: &str) -> String {
        let key = &self.w.kingdoms[k].key;
        self.data
            .declension
            .form(key, case)
            .map(str::to_owned)
            .or_else(|| {
                let setup = self.data.world.period(self.w.period);
                setup.kingdoms.get(k).map(|x| x.name.ru.clone())
            })
            .unwrap_or_else(|| key.clone())
    }

    /// «королевство Ливония» в падеже рода державы (`<KINGHOOD:case> <KINGDOM>`).
    fn realm_of(&self, k: usize, case: &str) -> String {
        let titles = self
            .ft
            .kingdom_titles(self.w.period, &self.w.kingdoms[k].key);
        format!(
            "{} {}",
            self.ft.kinghood(&titles.title, case),
            self.kingdom(k, "base")
        )
    }
}

fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Слухи о державе `k` — строки `Texts/spy/rumors.ini`, условия — по живому миру.
fn rumours(cx: &Cx) -> Vec<String> {
    let (w, me, k) = (cx.w, cx.me, cx.k);
    let dt = DiplTables::from_sim(cx.t);
    let ours = w.strength_ratio(&dt, me, k);
    let (base, gen_, inst) = (
        upper_first(&cx.realm_of(k, "base")),
        cx.realm_of(k, "gen"),
        cx.realm_of(k, "inst"),
    );
    let mut out = Vec::new();
    if w.at_war(me, k) {
        let end = match ours {
            131.. => "Наш противник слабее, поэтому скорее займет оборонительную позицию.",
            77..=130 => "Наши силы равны.",
            _ => "Наш противник сильнее нас и вполне может вторгнуться на нашу территорию.",
        };
        out.push(format!(
            "В настоящий момент мы с {inst} находимся в состоянии войны. {end}"
        ));
    } else if ours >= 200 {
        out.push(format!(
            "{base} трепещет пред нашей мощью. Весьма маловероятно, чтобы эта страна объявила нам войну."
        ));
    } else if ours <= 50 && w.relation(me, k) < 0 {
        out.push(format!(
            "Правитель {gen_} уверен, что может победить нас. Весьма вероятно, что он объявит нам войну."
        ));
    }
    for e in w.enemies_of(k).into_iter().filter(|&e| e != me) {
        let r = w.strength_ratio(&dt, k, e);
        let name = cx.kingdom(k, "base");
        let end = match r {
            131.. => format!("Похоже, {name} побеждает."),
            77..=130 => "Похоже, что их силы равноценны.".to_owned(),
            _ => format!("Кажется, {name} проигрывает."),
        };
        out.push(format!(
            "{base} находится в состоянии войны с {}. {end}",
            cx.realm_of(e, "inst")
        ));
    }
    if w.kingdoms[k].provinces.iter().any(|&p| {
        w.armies
            .armies
            .values()
            .any(|a| a.rebel.is_some() && a.province == p)
    }) {
        out.push(format!(
            "{base} испытывает серьезные внутренние затруднения с повстанцами. Войско этой страны слишком занято подавлением бунтов."
        ));
    }
    // журнал слухов: последние вести об этой державе
    out.extend(
        w.diplomacy
            .rumors
            .iter()
            .rev()
            .filter(|r| r.a == k || r.b == k)
            .take(6)
            .map(|r| r.text_ru(&cx.kingdom(r.a, "base"), &cx.kingdom(r.b, "base"))),
    );
    if out.is_empty() {
        out.push(format!(
            "Мы не слышали о {} ничего интересного.",
            cx.realm_of(k, "prep")
        ));
    }
    out
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn rebuild(
    mut commands: Commands,
    time: Res<Time>,
    art: Option<Res<ForeignArt>>,
    fonts: Option<Res<Fonts>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    (tables, ft, kt, towns): (
        Option<Res<SimTablesRes>>,
        Option<Res<FamilyTablesRes>>,
        Option<Res<KnightTablesRes>>,
        Option<Res<TownTexts>>,
    ),
    world: Option<Res<SimWorldRes>>,
    open: Res<OpenWindows>,
    pointer: Res<UiPointer>,
    mut ui: ResMut<ForeignUi>,
    mut hits: ResMut<Hits>,
    contents: Query<(Entity, &Content)>,
    mut last: Local<Option<(ForeignUi, Option<ProvinceId>, Option<IRect>)>>,
    mut age: Local<f32>,
) {
    let (Some(art), Some(fonts), Some(data), Some(session), Some(world)) =
        (art, fonts, data, session, world)
    else {
        return;
    };
    let (Some(tables), Some(ft), Some(kt), Some(towns)) = (tables, ft, kt, towns) else {
        return;
    };
    let w = &world.0;
    let target = open
        .is_open(WinKind::Foreign)
        .then(|| Some((session.selected?, owner_of(w, &session)?, w.player?)))
        .flatten();
    let Some((pid, k, me)) = target else {
        if last.take().is_some() {
            for (e, _) in &contents {
                commands.entity(e).despawn_children();
            }
            *hits = Hits::default();
        }
        return;
    };
    // пересборка: состояние, провинция, кнопка под курсором; числа — раз в полсекунды
    let hover = pointer.cursor.and_then(|v| hits.at(v)).map(|h| h.rect);
    *age += time.delta_secs();
    let now = (ui.clone(), session.selected, hover);
    if last.as_ref() == Some(&now) && *age < REFRESH_S {
        return;
    }
    if last.as_ref().map(|l| l.1) != Some(session.selected) {
        info!(
            "панель чужой державы: {} — владелец {}",
            data.world.province(pid).map_or("?", |p| p.name.ru.as_str()),
            w.kingdoms[k].key
        );
    }
    *age = 0.0;
    *last = Some(now);
    let cx = Cx {
        w,
        t: &tables,
        ft: &ft,
        kt: &kt,
        data: &data,
        towns: &towns,
        me,
        k,
        pid,
    };
    let mut fresh = Hits::default();
    for (e, c) in &contents {
        commands.entity(e).despawn_children();
        let mut pen = Pen {
            commands: &mut commands,
            fonts: &fonts,
            art: &art,
            parent: e,
            origin: if c.0 == WinKind::Foreign {
                PANEL
            } else {
                SCROLL
            },
            cursor: pointer.cursor,
            hits: Vec::new(),
        };
        if c.0 == WinKind::Foreign {
            if ui.kingdom {
                draw_kingdom(&mut pen, &cx, &ui);
            } else {
                draw_realm(&mut pen, &cx);
            }
            fresh.panel = pen.hits;
        } else if let Some(s) = ui.scroll {
            draw_scroll(&mut pen, &cx, s, &mut ui);
            fresh.scroll = pen.hits;
        }
    }
    *hits = fresh;
}

/// Два герба по краям: щелчок переключает провинцию и державу.
fn draw_shields(pen: &mut Pen, cx: &Cx) {
    let tip = format!(
        "Штандарт {}. Щелкните, чтобы переключить отображение информации о державе и о провинции!",
        cx.realm_of(cx.k, "gen")
    );
    for x in [-2, 722] {
        pen.shield(cx, cx.k, true, x, 88);
        pen.hit(IRect::new(x, 88, 67, 83), Act::Swap, tip.clone());
    }
}

/// Имя на ленте с золотым значком веры слева от него.
fn draw_title(pen: &mut Pen, cx: &Cx, name: &str, tip: String) {
    let r = IRect::new(219, 12, 350, 36);
    pen.label(name, "old_eng_14", Color::BLACK, PALE, r);
    let w = pen.fonts.measure("old_eng_14", name);
    let x = r.x + ((r.w as f32 - w) / 2.0) as i32 - 28;
    let faith = cx.w.kingdoms[cx.k].religion as i32;
    let img = pen.art.get("faiths_title");
    pen.image(img, Some(IRect::new(faith * 27, 0, 27, 27)), x, 18, 0.6);
    pen.hit(r, Act::Tip, tip);
}

fn draw_realm(pen: &mut Pen, cx: &Cx) {
    pen.ui("realm_back", 0, 0, 0.0);
    draw_shields(pen, cx);
    let Some(p) = cx.w.province(cx.pid) else {
        return;
    };
    let info = cx.data.world.province(cx.pid);
    let realm = info.map_or_else(|| p.key.clone(), |x| x.name.ru.clone());
    let town = info
        .and_then(|x| x.town.as_deref())
        .and_then(|t| cx.towns.town_ru(t))
        .map_or_else(|| realm.clone(), str::to_owned);
    draw_title(
        pen,
        cx,
        &town,
        format!(
            "Город {town}, провинция {realm}. Владелец — {}.",
            cx.realm_of(cx.k, "base")
        ),
    );
    pen.label(
        realm,
        "mon_cor_14",
        LIGHT,
        Color::BLACK,
        IRect::new(212, 34, 350, 36),
    );
    // риск мятежа: спокойно — зелёным, до 25 % — оранжевым, выше — красным
    let risk = p.risk.max(0);
    let color = match risk {
        0 => Color::srgb(0.0, 1.0, 0.0),
        1..=25 => Color::srgb_u8(240, 135, 19),
        _ => Color::srgb(1.0, 0.0, 0.0),
    };
    let r = IRect::new(142, 90, 50, 36);
    pen.label(risk.to_string(), "old_eng_14", color, Color::BLACK, r);
    pen.hit(
        IRect::new(88, 84, 110, 48),
        Act::Tip,
        format!("Риск мятежа в провинции: {risk}%."),
    );
    // особенности провинции
    for (f, x) in p.features.iter().zip([289, 363, 437]) {
        let i = Feature::ALL.iter().position(|y| *y == f).unwrap_or(0) as i32;
        let img = pen.art.features.clone();
        pen.image(img, Some(IRect::new(i * 58, 0, 58, 58)), x, 77, 0.4);
        let (name, about) = cx.towns.feature_ru(f.id());
        pen.hit(
            IRect::new(x, 77, 58, 58),
            Act::Tip,
            format!("{name}. {about}"),
        );
    }
    // выход провинции за такт
    let y = p.output.yield_;
    let icon = IRect::new(572, 83, 27, 27);
    let faith = cx.w.kingdoms[cx.k].religion as i32;
    let img = pen.art.get("faiths_title");
    pen.image(
        img,
        Some(IRect::new(faith * 27, 0, 27, 27)),
        icon.x,
        icon.y,
        0.4,
    );
    for (v, r, tip) in [
        (y.piety, IRect::new(588, 88, 24, 16), "Благочестие"),
        (y.gold, IRect::new(638, 88, 24, 16), "Золото"),
        (y.books, IRect::new(691, 88, 24, 16), "Книги"),
        (y.food, IRect::new(586, 114, 24, 16), "Еда"),
        (y.workers, IRect::new(642, 114, 24, 16), "Работники"),
    ] {
        pen.label(v.to_string(), "mon_cor_12", Color::BLACK, PALE, r);
        pen.hit(
            IRect::new(r.x - 20, r.y - 3, r.w + 20, 24),
            Act::Tip,
            format!("{tip}: {v} — столько даёт провинция."),
        );
    }
}

fn draw_kingdom(pen: &mut Pen, cx: &Cx, ui: &ForeignUi) {
    let (w, k, me) = (cx.w, cx.k, cx.me);
    pen.ui("kingdom_back", 0, 0, 0.0);
    pen.ui("plaque", 201, 0, 0.3);
    draw_shields(pen, cx);
    let faith = w.kingdoms[k].religion as i32;
    for x in [107, 638] {
        let img = pen.art.get("faiths");
        pen.image(img, Some(IRect::new(faith * 41, 0, 41, 39)), x, 89, 0.4);
    }
    draw_title(
        pen,
        cx,
        &cx.kingdom(k, "base"),
        format!("{}.", upper_first(&cx.realm_of(k, "base"))),
    );
    // король: имя на ленте, портрет — аудиенция, титул и возраст слева, нрав справа
    let titles = cx.ft.kingdom_titles(w.period, &w.kingdoms[k].key);
    let photo = IRect::new(350, 63, 86, 106);
    if let Some(m) = &w.kingdoms[k].court.family.king {
        pen.label(
            cx.kt.name(&m.name, "base"),
            "mon_cor_14",
            LIGHT,
            Color::BLACK,
            IRect::new(212, 34, 350, 36),
        );
        let i = m.portrait as i32;
        let src = IRect::new((i % 32) * 86, (i / 32) * 106, 86, 106);
        let img = pen.art.portraits.clone();
        pen.image(img, Some(src), photo.x, photo.y, 0.1);
        let stage = m.stage(w.armies.time_ms);
        pen.label(
            cx.ft.age(stage, "base"),
            "mon_cor_13",
            Color::WHITE,
            Color::BLACK,
            IRect::new(215, 88, 120, 36),
        );
    }
    pen.ui("king_frame", 344, 60, 0.2);
    pen.hit(
        photo,
        Act::Audience,
        format!(
            "Аудиенция. Щелкните, чтобы запросить аудиенцию у правителя {}!",
            cx.realm_of(k, "gen")
        ),
    );
    pen.label(
        cx.ft.title(&titles.king, "cap"),
        "mon_cor_14",
        Color::WHITE,
        Color::BLACK,
        IRect::new(215, 66, 120, 36),
    );
    let ruler = w.diplomacy.ruler(k);
    for (s, y) in [(ruler.trait_.name_ru(), 68), (ruler.profile.name_ru(), 88)] {
        pen.label(
            s,
            "mon_cor_13",
            Color::WHITE,
            Color::BLACK,
            IRect::new(464, y, 100, 36),
        );
    }
    // отношения: полоса −1000…1000 с указателем
    let rel = w.relation(me, k);
    pen.ui("rel_bar", 225, 131, 0.4);
    let at = (rel - REL_MIN) * 97 / (REL_MAX - REL_MIN);
    pen.ui("rel_pointer", 225 + at - 4, 128, 0.5);
    let level = upper_first(w.rel_level(me, k).name_ru());
    pen.label(
        level.clone(),
        "mon_cor_13",
        LIGHT,
        Color::BLACK,
        IRect::new(225, 146, 100, 16),
    );
    pen.hit(
        IRect::new(222, 126, 104, 36),
        Act::Tip,
        format!(
            "Отношения, установившиеся между {} и {}: {} ({rel}).",
            cx.kingdom(me, "inst"),
            cx.kingdom(k, "inst"),
            level.to_lowercase()
        ),
    );
    // договоры: цветной — есть, серый — нет; у войны и мира — мечи и голубь
    let (us, them) = (
        upper_first(&cx.realm_of(me, "base")),
        cx.realm_of(k, "base"),
    );
    let war = w.at_war(me, k);
    let kin = w.diplomacy.relations.married(me, k) || w.kin(me, k);
    let pacts: [(&str, i32, i32, bool, String); 5] = [
        (
            "marriage",
            455,
            138,
            kin,
            if kin {
                format!("Брачный союз. {us} и {them} состоят в родстве.")
            } else {
                format!("Нет династического брака. {us} и {them} не состоят в родстве.")
            },
        ),
        (
            "war_peace",
            500,
            135,
            war,
            format!(
                "{}. {us} находится в состоянии {} с {}.",
                if war { "Война" } else { "Мир" },
                if war { "войны" } else { "мира" },
                cx.realm_of(k, "inst")
            ),
        ),
        (
            "trade",
            550,
            136,
            w.has_trade(me, k),
            if w.has_trade(me, k) {
                format!("Торговое соглашение. {us} и {them} уже ведут торговлю.")
            } else {
                format!("Нет торгового соглашения. {us} и {them} его пока не подписали.")
            },
        ),
        (
            "nap",
            600,
            138,
            w.has_nap(me, k),
            if w.has_nap(me, k) {
                format!("Пакт о ненападении. {us} и {them} его уже заключили.")
            } else {
                format!("Нет пакта о ненападении. {us} и {them} его пока не заключили.")
            },
        ),
        (
            "alliance",
            650,
            138,
            w.allied(me, k),
            if w.allied(me, k) {
                format!("Союзный договор. {us} и {them} уже заключили союз.")
            } else {
                format!("Нет союзного договора. {us} и {them} его пока не заключили.")
            },
        ),
    ];
    for (name, x, y, on, tip) in pacts {
        let img = pen.art.get(name);
        let row = if on { 0 } else { 40 };
        pen.image(img, Some(IRect::new(0, row, 50, 40)), x, y, 0.4);
        pen.hit(IRect::new(x, y, 50, 38), Act::Tip, tip);
    }
    let of = cx.realm_of(k, "gen");
    for (name, x, s, tip) in [
        (
            "but_economy",
            73,
            Scroll::Economy,
            format!(
                "Экономическая информация. Щелкните, чтобы получить сведения об экономике {of}!"
            ),
        ),
        (
            "but_rumours",
            113,
            Scroll::Rumours,
            format!(
                "Ценные слухи. Щелкните, чтобы узнать, что говорят о {}!",
                cx.realm_of(k, "prep")
            ),
        ),
        (
            "but_policy",
            153,
            Scroll::Stances,
            format!(
                "Политическая информация. Щелкните, чтобы узнать больше о врагах и союзниках {of}!"
            ),
        ),
    ] {
        let r = IRect::new(x, 135, 40, 38);
        pen.button(name, r, ui.scroll == Some(s), Act::Scroll(s), &tip);
    }
}

fn draw_scroll(pen: &mut Pen, cx: &Cx, s: Scroll, ui: &mut ForeignUi) {
    let (w, k) = (cx.w, cx.k);
    pen.ui("scroll", 0, 0, 0.0);
    let (title, y) = match s {
        Scroll::Economy => ("Экономика", 25),
        Scroll::Rumours => ("Слухи", 17),
        Scroll::Stances => ("Дипломатический статус", 17),
    };
    pen.label(
        title,
        "old_eng_22",
        TITLE,
        Color::NONE,
        IRect::new(0, y, 394, 40),
    );
    pen.button("close", CLOSE, false, Act::CloseScroll, "Закрыть");
    match s {
        Scroll::Economy => {
            for y in [96, 130, 165, 198] {
                pen.ui("separator", 26, y, 0.2);
            }
            let kd = &w.kingdoms[k];
            for (name, v, y, coin) in [
                ("Доход", kd.balance.income, 67, true),
                ("В казне", kd.treasury.gold, 102, true),
                ("Сила державы", kd.power, 137, false),
                ("Провинции", kd.provinces.len() as i64, 172, false),
                ("Торговый потенциал", w.trade_potential(cx.t, k), 207, false),
            ] {
                pen.ink(name, INK, 30, y + 2, 200);
                pen.ink(v.to_string(), Color::BLACK, 240, y + 2, 60);
                if coin {
                    pen.ui("coin", 300, y + 3, 0.4);
                }
            }
        }
        Scroll::Rumours => {
            let list = rumours(cx);
            ui.rumour = ui.rumour.min(list.len() - 1);
            pen.ink(list[ui.rumour].clone(), TITLE, 50, 69, 300);
            pen.label(
                format!("{} / {}", ui.rumour + 1, list.len()),
                "mon_cor_12",
                INK,
                Color::NONE,
                IRect::new(120, 229, 60, 32),
            );
            if ui.rumour > 0 {
                let r = IRect::new(43, 229, 32, 32);
                pen.button("arrow_l", r, false, Act::Rumour(-1), "Предыдущий слух");
            }
            if ui.rumour + 1 < list.len() {
                let r = IRect::new(80, 229, 32, 32);
                pen.button("arrow_r", r, false, Act::Rumour(1), "Следующий слух");
            }
        }
        Scroll::Stances => {
            for y in [106, 175] {
                pen.ui("separator", 26, y, 0.2);
            }
            let (last, last_y) = match w.kingdoms[k].suzerain {
                Some(s) => (("Сеньор:", vec![s]), 180),
                None => (("Вассалы:", w.vassals_of(k)), 180),
            };
            for (row, ((name, list), y)) in [
                (("Противники:", w.enemies_of(k)), 45),
                (("Союзники:", w.allies_of(k)), 112),
                (last, last_y),
            ]
            .into_iter()
            .enumerate()
            {
                pen.ink(name, INK, 30, y + 2, 200);
                let pages = list.len().div_ceil(SHIELDS_ROW).max(1);
                ui.pages[row] = ui.pages[row].min(pages - 1);
                let first = ui.pages[row] * SHIELDS_ROW;
                for (i, &o) in list.iter().skip(first).take(SHIELDS_ROW).enumerate() {
                    let (x, sy) = (30 + i as i32 * 31, y + 22);
                    pen.shield(cx, o, false, x, sy);
                    pen.hit(
                        IRect::new(x, sy, 27, 33),
                        Act::Kingdom(o),
                        upper_first(&cx.realm_of(o, "base")),
                    );
                }
                if ui.pages[row] > 0 {
                    let r = IRect::new(315, y + 23, 32, 32);
                    pen.button("arrow_l", r, false, Act::Page(row, -1), "");
                }
                if ui.pages[row] + 1 < pages {
                    let r = IRect::new(348, y + 23, 32, 32);
                    pen.button("arrow_r", r, false, Act::Page(row, 1), "");
                }
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn tooltip(
    pointer: Res<UiPointer>,
    hits: Res<Hits>,
    open: Res<OpenWindows>,
    fonts: Option<Res<Fonts>>,
    tip: Single<(&mut Transform, &mut Visibility, &Children), With<ForeignTip>>,
    mut texts: Query<&mut BitmapText>,
    mut backs: Query<&mut Sprite, With<ForeignTipBack>>,
) {
    let (mut tf, mut vis, children) = tip.into_inner();
    let found = pointer
        .cursor
        .filter(|_| open.is_open(WinKind::Foreign) && !open.center_open())
        .and_then(|v| hits.at(v).map(|h| (h.tip.clone(), v)))
        .filter(|(t, _)| !t.is_empty());
    let (Some((text, v)), Some(fonts)) = (found, fonts) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let Some(f) = fonts.get("mon_cor_14") else {
        return;
    };
    let lines = f.font.wrap(&text, TIP_W);
    let wide = lines.iter().map(|l| f.font.measure(l)).fold(0.0, f32::max);
    let h = lines.len() as f32 * fonts.height("mon_cor_14");
    let x = (v.x + 16.0).min(1024.0 - wide - 12.0);
    let y = if v.y + 24.0 + h > 760.0 {
        v.y - h - 12.0
    } else {
        v.y + 24.0
    };
    tf.translation = virtual_to_world(Vec2::new(x, y)).extend(Z_TOOLTIP + 1.0);
    vis.set_if_neq(Visibility::Inherited);
    for c in children.iter() {
        if let Ok(mut t) = texts.get_mut(c)
            && t.text != text
        {
            t.text = text.clone();
        }
        if let Ok(mut s) = backs.get_mut(c) {
            let size = Some(Vec2::new(wide + 10.0, h + 7.0));
            if s.custom_size != size {
                s.custom_size = size;
            }
        }
    }
}
