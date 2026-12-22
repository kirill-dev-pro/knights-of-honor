//! Панели политической карты: кнопки фильтров на месте миникарты (`politmapbtnswnd.in2`), легенды
//! (`politmaplegend*.in2`) и нижние панели фильтров «Товары», «Отряды», «Здания»
//! (`politmapassets.in2`, `politmapunits.in2`, `politmapbuildings.in2`; сетки значков — из exe).

use bevy::prelude::*;

use super::advantages::AdvData;
use super::front::Front;
use super::load::{GameData, PolitFilter, Session};
use super::orig::{
    BLACK, Canvas, OrigArt, OrigDraw, OrigTexts, Surface, Tip, TipOut, WHITE, hit_at, plain,
};
use super::parts::slug;
use super::screen::At;
use super::sim::{SimTablesRes, SimWorldRes};
use super::strat::{KingdomArt, rgba, sprite_image};
use super::text::Fonts;
use super::town::TownTexts;
use super::ui::{OpenWindows, UiPointer, UiWindow};
use crate::data::screens::IRect;
use crate::sim::army::{UnitDef, UnitId};
use crate::sim::army_world::RecruitInto;
use crate::sim::tables::{BuildingId, Feature, GoodId};
use crate::sim::{SimTables, SimWorld};
use crate::view::raster::recolor;
use crate::view::{Place, virtual_to_world};

const BTNS: IRect = IRect::new(775, 600, 249, 168);
const LOW: IRect = IRect::new(0, 657, 784, 111);
const BUILDINGS: IRect = IRect::new(0, 636, 785, 132);
/// Над рамой экрана, под окнами.
const Z: f32 = 24.0;
const FRAME_MS: f32 = 100.0;

/// Что показывает фильтр «Товары».
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asset {
    Feature(Feature),
    Good(GoodId),
}

/// Выбор на панелях фильтров.
#[derive(Resource, Default, Debug)]
pub struct PolitUi {
    pub asset: Option<Asset>,
    pub unit: Option<UnitId>,
    /// Вкладка построек: 0 военные, 1 гражданские, 2 особенные.
    tab: usize,
    buildings: [Option<BuildingId>; 3],
    legend: bool,
}

impl PolitUi {
    pub fn picked_building(&self) -> Option<BuildingId> {
        self.buildings[self.tab]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Filter(PolitFilter),
    Exit,
    Legend,
    Asset(Asset),
    Unit(UnitId),
    Tab(usize),
    Building(BuildingId),
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Part {
    Buttons,
    Legend,
    Low,
}

pub struct PolitUiPlugin;

impl Plugin for PolitUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PolitUi>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (paint_units, panels.in_set(OrigDraw)).chain());
    }
}

fn spawn(mut commands: Commands) {
    for (part, place, dz) in [
        (Part::Buttons, Place::BottomRight, 0.0),
        (Part::Legend, Place::BottomRight, 1.0),
        (Part::Low, Place::BottomLeft, 0.0),
    ] {
        commands.spawn((
            part,
            At(place),
            Surface::default(),
            Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z + dz)),
            Visibility::Inherited,
        ));
    }
}

/// Кнопка фильтра: место, картинка, подсказка.
const FILTERS: [(PolitFilter, &str, &str); 8] = [
    (PolitFilter::Vassals, "political", "politmap_normal"),
    (PolitFilter::Relation, "relations", "politmap_relation"),
    (PolitFilter::Stance, "stance", "politmap_stance"),
    (PolitFilter::Religion, "religions", "politmap_religion"),
    (PolitFilter::RevoltRisk, "revolt", "politmap_revoltrisk"),
    (PolitFilter::Assets, "assets", "politmap_assets"),
    (PolitFilter::Units, "units", "politmap_units"),
    (PolitFilter::Buildings, "buildings", "politmap_buildings"),
];

fn grid_button(i: usize) -> IRect {
    IRect::new(21 + 70 * (i as i32 % 3), 41 + 39 * (i as i32 / 3), 72, 39)
}

/// Легенда: верх и высота окна (x = 600, ширина 348), строки `politicallegend` (первая — заголовок).
type LegendRow = (i32, i32, i32, i32, &'static str);

fn legend(f: PolitFilter) -> (&'static str, i32, i32, &'static [LegendRow]) {
    match f {
        PolitFilter::Vassals => (
            "vassals",
            127,
            426,
            &[
                (62, 5, 220, 30, "vassals_title"),
                (66, 57, 260, 30, "vassals_marshal"),
                (67, 109, 260, 30, "vassals_prince"),
                (67, 166, 260, 30, "vassals_king"),
                (67, 218, 260, 30, "vassals_rebel"),
                (68, 267, 260, 30, "vassals_battle"),
                (68, 316, 260, 30, "vassals_rebellion"),
                (68, 360, 260, 55, "vassals_vassal"),
            ],
        ),
        PolitFilter::Relation => (
            "relation",
            177,
            376,
            &[
                (62, 5, 220, 30, "relations_title"),
                (36, 39, 260, 30, "relations_rel"),
                (239, 64, 60, 30, "relations_good"),
                (37, 64, 60, 30, "relations_bad"),
                (68, 106, 260, 30, "relations_war"),
                (69, 144, 260, 30, "relations_trade"),
                (70, 180, 260, 30, "relations_na"),
                (69, 214, 260, 30, "relations_alliance"),
                (69, 247, 260, 30, "relations_princess"),
                (68, 281, 260, 30, "relations_prince"),
                (68, 317, 260, 30, "relations_marriage"),
            ],
        ),
        PolitFilter::Stance => (
            "stance",
            246,
            307,
            &[
                (62, 5, 220, 30, "stance_title"),
                (66, 53, 260, 30, "stance_war"),
                (66, 95, 260, 30, "stance_peace"),
                (66, 137, 260, 30, "stance_trade"),
                (66, 179, 260, 30, "stance_na"),
                (66, 222, 260, 30, "stance_alliance"),
            ],
        ),
        PolitFilter::Religion => (
            "religion",
            127,
            426,
            &[
                (62, 5, 220, 30, "religion_title"),
                (66, 55, 260, 30, "religion_cat"),
                (66, 96, 260, 30, "religion_cat_ex"),
                (66, 139, 260, 30, "religion_ort"),
                (66, 181, 260, 30, "religion_ort_ind"),
                (66, 223, 260, 30, "religion_muslim"),
                (66, 264, 260, 30, "religion_pagan"),
                (67, 305, 260, 60, "religion_realm"),
                (113, 352, 210, 30, "religion_conversion"),
            ],
        ),
        PolitFilter::RevoltRisk => (
            "revolt",
            281,
            272,
            &[
                (62, 5, 220, 30, "rebellion_title"),
                (33, 41, 260, 30, "rebellion_levels"),
                (40, 162, 260, 30, "rebellion_risk"),
                (31, 189, 65, 30, "rebellion_low"),
                (245, 189, 65, 30, "rebellion_high"),
            ],
        ),
        PolitFilter::Assets => (
            "assets",
            303,
            250,
            &[
                (62, 5, 220, 30, "assets_title"),
                (66, 54, 260, 30, "assets_assets"),
                (66, 96, 260, 30, "assets_val"),
                (66, 137, 260, 30, "assets_val_stripe"),
                (67, 179, 260, 30, "assets_exo"),
            ],
        ),
        PolitFilter::Units => (
            "units",
            217,
            336,
            &[
                (62, 5, 220, 30, "units_title"),
                (66, 55, 260, 30, "units_avail"),
                (67, 96, 260, 30, "units_can"),
                (68, 135, 260, 60, "units_enemy_avail"),
                (68, 177, 260, 60, "units_enemy_can"),
                (72, 253, 260, 30, "units_unavail"),
            ],
        ),
        PolitFilter::Buildings => (
            "buildings",
            217,
            336,
            &[
                (62, 5, 220, 30, "buildings_title"),
                (66, 54, 260, 30, "buildings_avail"),
                (67, 96, 260, 30, "buildings_can"),
                (68, 138, 260, 30, "buildings_enemy_avail"),
                (69, 179, 260, 30, "buildings_enemy_can"),
                (79, 254, 260, 30, "buildings_progress"),
            ],
        ),
    }
}

/// Отряды панели в порядке оригинала (скриншот 60).
const UNITS: [&str; 42] = [
    "militia",
    "swordsman",
    "archer",
    "spearman",
    "cavalry",
    "horse archer",
    "man at arms",
    "saracen",
    "desert archer",
    "desert cavalry",
    "desert spearman",
    "templar",
    "highlander",
    "norman",
    "teutonic champion",
    "viking",
    "halberdier",
    "crossbowman",
    "longbowman",
    "janissary",
    "hobilar",
    "mongol",
    "cataphract",
    "feudal knight",
    "boyar",
    "camel rider",
    "varangian",
    "pronoi",
    "steppe cavalry",
    "ghulam cavalry",
    "slav bowman",
    "slav axeman",
    "roman infantry",
    "heavy crossbow",
    "jinetes",
    "heavy archer",
    "heavy swordsman",
    "spahia",
    "akyndjia",
    "bowman",
    "axeman",
    "mameluk",
];

fn panel_units(t: &SimTables) -> impl Iterator<Item = (UnitId, &UnitDef)> {
    UNITS.iter().filter_map(|id| {
        let i = t.army.units.iter().position(|d| d.id == *id)?;
        Some((i as UnitId, &t.army.units[i]))
    })
}

/// Значки отрядов в цвете державы игрока: `unit_s` + вес `unit_w` → `unit_c/<цвет>/<имя>`.
fn paint_units(
    art: Res<OrigArt>,
    strat: Option<Res<KingdomArt>>,
    (data, world, session): (
        Option<Res<GameData>>,
        Option<Res<SimWorldRes>>,
        Option<Res<Session>>,
    ),
    mut images: ResMut<Assets<Image>>,
    mut done: Local<Option<u8>>,
) {
    let (Some(strat), Some(data), Some(world), Some(session)) = (strat, data, world, session)
    else {
        return;
    };
    if !session.political || session.filter != PolitFilter::Units || strat.ramps.is_empty() {
        return;
    }
    let color = my_color(&data, &world.0);
    if *done == Some(color) {
        return;
    }
    let ramp = &strat.ramps[color as usize % strat.ramps.len()];
    let mut all = Vec::new();
    for id in UNITS {
        let s = slug(id);
        let (rgb, w) = (art.get(&format!("unit_s/{s}")), art.get(&format!("unit_w/{s}")));
        let (Some(a), Some(b)) = (
            rgba(&images, &rgb),
            rgba(&images, &w),
        ) else {
            return;
        };
        all.push((s, recolor(&a, &b, ramp)));
    }
    for (s, r) in all {
        let h = images.add(sprite_image(r));
        art.put(format!("unit_c/{color}/{s}"), h);
    }
    *done = Some(color);
}

fn my_color(data: &GameData, w: &SimWorld) -> u8 {
    w.player
        .and_then(|k| data.world.period(w.period).kingdoms.get(k))
        .map_or(0, |k| k.color1)
}

/// Постройки вкладки; улучшение стоит на вкладке того, что улучшает.
fn tab_buildings(t: &SimTables, tab: usize) -> impl Iterator<Item = BuildingId> + '_ {
    let group = [2, 0, 1][tab];
    (0..t.buildings.len()).filter(move |&b| {
        let of = t.buildings[b].upgrade_of.unwrap_or(b);
        t.buildings[of].ui_group == group
    })
}

fn low_rect(f: PolitFilter) -> Option<IRect> {
    match f {
        PolitFilter::Assets | PolitFilter::Units => Some(LOW),
        PolitFilter::Buildings => Some(BUILDINGS),
        _ => None,
    }
}

struct Cx<'a> {
    w: &'a SimWorld,
    t: &'a SimTables,
    texts: &'a OrigTexts,
    towns: Option<&'a TownTexts>,
    goods: Option<&'a AdvData>,
    ui: &'a PolitUi,
    filter: PolitFilter,
    /// Цвет державы игрока.
    color: u8,
    /// Кадр мерцающей рамки выбора.
    frame: i32,
}

#[allow(clippy::too_many_arguments)]
fn panels(
    mut commands: Commands,
    (art, fonts, texts, towns, goods): (
        Res<OrigArt>,
        Option<Res<Fonts>>,
        Res<OrigTexts>,
        Option<Res<TownTexts>>,
        Option<Res<AdvData>>,
    ),
    (data, tables, world, session): (
        Option<Res<GameData>>,
        Option<Res<SimTablesRes>>,
        Option<Res<SimWorldRes>>,
        Option<ResMut<Session>>,
    ),
    front: Option<Res<Front>>,
    scene: Option<Res<super::battle_view::Scene>>,
    buttons: Res<ButtonInput<MouseButton>>,
    time: Res<Time<Real>>,
    open: Res<OpenWindows>,
    wins: Query<&UiWindow>,
    mut pointer: ResMut<UiPointer>,
    mut ui: ResMut<PolitUi>,
    mut tip: ResMut<TipOut>,
    mut parts: Query<(Entity, &Part, &At, &mut Surface)>,
) {
    let (Some(fonts), Some(tables), Some(world), Some(mut session)) =
        (fonts, tables, world, session)
    else {
        return;
    };
    let on = session.political
        && front.is_none_or(|f| !f.visible())
        && scene.is_none_or(|s| s.battle.is_none());
    if on && ui.unit.is_none() {
        first_choice(&mut ui, &tables.0);
    }
    let filter = session.filter;
    let mut rects = Vec::new();
    if on {
        rects.push((Place::BottomRight, BTNS));
        rects.extend(low_rect(filter).map(|r| (Place::BottomLeft, r)));
        if ui.legend {
            let (_, y, h, _) = legend(filter);
            rects.push((Place::BottomRight, IRect::new(600, y, 348, h)));
        }
    }
    let covered = wins.iter().any(|w| open.is_open(w.kind) && pointer.on(w));
    let cx = Cx {
        w: &world.0,
        t: &tables.0,
        texts: &texts,
        towns: towns.as_deref(),
        goods: goods.as_deref(),
        ui: &ui,
        filter,
        color: data.as_ref().map_or(0, |d| my_color(d, &world.0)),
        frame: (time.elapsed_secs() * 1000.0 / FRAME_MS) as i32 % 12,
    };
    let mut click = None;
    for (e, part, at, mut surface) in &mut parts {
        let cursor = pointer.at(at.0).filter(|_| !covered);
        let origin = match part {
            Part::Buttons => (BTNS.x, BTNS.y),
            Part::Legend => (600, legend(filter).1),
            Part::Low => low_rect(filter).map_or((0, 0), |r| (r.x, r.y)),
        };
        let mut c: Canvas<Act> = Canvas::new(
            &art,
            &fonts,
            (0, 0),
            cursor.map(|v| v - Vec2::new(origin.0 as f32, origin.1 as f32)),
            buttons.pressed(MouseButton::Left),
        );
        if on {
            match part {
                Part::Buttons => draw_buttons(&mut c, &cx),
                Part::Legend if ui.legend => draw_legend(&mut c, &cx),
                Part::Low if filter == PolitFilter::Assets => draw_assets(&mut c, &cx),
                Part::Low if filter == PolitFilter::Units => draw_units(&mut c, &cx),
                Part::Low if filter == PolitFilter::Buildings => draw_buildings(&mut c, &cx),
                _ => {}
            }
        }
        if let Some(t) = c.tip.take() {
            tip.0 = Some(t);
        }
        let at = c.cursor;
        let hits = c.finish(&mut commands, e, &mut surface);
        commands.entity(e).insert(Transform::from_translation(
            virtual_to_world(Vec2::new(origin.0 as f32, origin.1 as f32))
                .extend(if *part == Part::Legend { Z + 1.0 } else { Z }),
        ));
        if buttons.just_pressed(MouseButton::Left)
            && let Some(a) = at.and_then(|v| hit_at(&hits, v)).and_then(|h| h.act)
        {
            click = Some(a);
        }
    }
    if pointer.polit != rects {
        pointer.polit = rects;
    }
    match click {
        Some(Act::Filter(f)) => session.filter = f,
        Some(Act::Exit) => session.political = false,
        Some(Act::Legend) => ui.legend = !ui.legend,
        Some(Act::Asset(a)) => ui.asset = Some(a),
        Some(Act::Unit(u)) => ui.unit = Some(u),
        Some(Act::Tab(i)) => ui.tab = i,
        Some(Act::Building(b)) => {
            let tab = ui.tab;
            ui.buildings[tab] = Some(b);
        }
        None => {}
    }
}

/// Оригинал открывает каждую панель на первом значке.
fn first_choice(ui: &mut PolitUi, t: &SimTables) {
    ui.asset = Some(Asset::Feature(Feature::ALL[0]));
    ui.unit = panel_units(t).next().map(|(u, _)| u);
    for (tab, b) in ui.buildings.iter_mut().enumerate() {
        *b = tab_buildings(t, tab).next();
    }
}

/// Кнопка-лист `imagesize = 3,2` (N, R, S; второй ряд — нажатая).
fn sheet_button(c: &mut Canvas<Act>, name: &str, r: IRect, on: bool, act: Act, tip: Tip) {
    let f = c.frame_of(r, 3, false, true);
    c.part(
        name,
        IRect::new(f * r.w, i32::from(on) * r.h, r.w, r.h),
        r.x,
        r.y,
    );
    c.hit(r, Some(act), || tip);
}

fn draw_buttons(c: &mut Canvas<Act>, cx: &Cx) {
    c.image("pbtn/back", 0, 0);
    for (i, (f, pic, key)) in FILTERS.into_iter().enumerate() {
        sheet_button(
            c,
            &format!("pbtn/but_{pic}"),
            grid_button(i),
            cx.filter == f,
            Act::Filter(f),
            cx.texts.tip(key),
        );
    }
    sheet_button(
        c,
        "pbtn/but_back",
        grid_button(8),
        false,
        Act::Exit,
        cx.texts.tip("politmap_exitpolit"),
    );
    let tip = cx.texts.tip("politmap_legend");
    c.button(
        "pbtn/but_legend",
        IRect::new(216, 8, 32, 23),
        3,
        cx.ui.legend,
        true,
        Act::Legend,
        || tip,
    );
}

fn draw_legend(c: &mut Canvas<Act>, cx: &Cx) {
    let (group, _, h, rows) = legend(cx.filter);
    c.image(&format!("pleg_{group}/back"), 0, 0);
    for (i, &(x, y, w, rh, key)) in rows.iter().enumerate() {
        let s = plain(&cx.texts.one(&format!("politicallegend;{key}")));
        let r = IRect::new(x, y, w, rh);
        if i == 0 {
            c.label(s, "legendtitle", BLACK, Some(WHITE.with_alpha(0.4)), r);
        } else {
            c.label(s, "legend", WHITE, Some(BLACK), r);
        }
    }
    // порядок кадров — N, R, S
    let tip = cx.texts.tip("ranking_close");
    c.button(
        "ranking/close",
        IRect::new(302, h - 29, 26, 25),
        3,
        false,
        true,
        Act::Legend,
        || tip,
    );
}

fn low_title(c: &mut Canvas<Act>, s: String, x: i32) {
    c.label(
        s,
        "notices",
        BLACK,
        Some(Color::srgba(253.0 / 255.0, 233.0 / 255.0, 150.0 / 255.0, 0.24)),
        IRect::new(x - 40, 2, 200, 20),
    );
}

/// Мерцающая рамка выбранного значка.
fn sel_frame(c: &mut Canvas<Act>, cx: &Cx, name: &str, w: i32, h: i32, x: i32, y: i32) {
    c.part(name, IRect::new(0, cx.frame * h, w, h), x - 5, y - 5);
}

fn draw_assets(c: &mut Canvas<Act>, cx: &Cx) {
    c.image("passets/back", 0, 0);
    low_title(c, cx.texts.one("politmapassets;assets"), 26);
    low_title(c, cx.texts.one("politmapassets;valuables"), 335);
    low_title(c, cx.texts.one("politmapassets;exotic"), 646);
    let Some(me) = cx.w.player else { return };
    let mut chosen = None;
    let mut cell = |c: &mut Canvas<Act>, pic: String, i: i32, first: i32, x0: i32, a: Asset, have: bool, tip: Tip| {
        let (x, y) = if i < first {
            (x0 + 34 * i, 31)
        } else {
            (x0 + 34 * (i - first), 65)
        };
        c.image(&pic, x, y);
        if have {
            c.image("passets/tick", x + 15, y + 15);
        }
        if cx.ui.asset == Some(a) {
            chosen = Some((x, y));
        }
        let mut tip = tip;
        tip.icon = None;
        c.hit(IRect::new(x, y, 30, 30), Some(Act::Asset(a)), || tip);
    };
    for (i, f) in Feature::ALL.into_iter().enumerate() {
        let (name, text) = cx
            .towns
            .map_or_else(Default::default, |t| t.feature_ru(f.id()));
        let have = cx.w.kingdoms[me]
            .provinces
            .iter()
            .any(|&p| cx.w.province(p).is_some_and(|p| p.features.has(f)));
        cell(
            c,
            format!("eco/assets/small/{}", slug(f.id())),
            i as i32,
            4,
            17,
            Asset::Feature(f),
            have,
            Tip::new(name, text),
        );
    }
    let (mut common, mut rare) = (0, 0);
    for (g, d) in cx.t.goods.iter().enumerate() {
        let a = Asset::Good(g as GoodId);
        let have = cx.w.kingdoms[me].goods.has(g as GoodId);
        let tip = Tip::new(d.name.clone(), cx.goods.map_or_else(String::new, |t| plain(&t.texts.good_desc(g as GoodId))));
        let id = slug(&d.id);
        if d.exotic {
            cell(c, format!("eco/exotics/small/{id}"), rare, 3, 635, a, have, tip);
            rare += 1;
        } else {
            cell(c, format!("eco/valuables/small/{id}"), common, 9, 225, a, have, tip);
            common += 1;
        }
    }
    if let Some((x, y)) = chosen {
        sel_frame(c, cx, "passets/frame-anim", 40, 42, x, y);
    }
}

fn draw_units(c: &mut Canvas<Act>, cx: &Cx) {
    c.image("punits/back", 0, 0);
    low_title(c, cx.texts.one("politmapunits;units"), 337);
    let Some(me) = cx.w.player else { return };
    // где свои земли дают отряд прямо сейчас
    let mut have = std::collections::BTreeSet::new();
    let mut known = std::collections::BTreeSet::new();
    for &p in &cx.w.kingdoms[me].provinces {
        for o in cx.w.recruit_options(cx.t, me, p, RecruitInto::Garrison) {
            known.insert(o.unit);
            if !o.blocks.iter().any(|b| b.is_hard()) {
                have.insert(o.unit);
            }
        }
    }
    let mut chosen = None;
    for (i, (u, d)) in panel_units(cx.t).enumerate() {
        let (x, y) = (17 + 36 * (i as i32 % 21), 30 + 36 * (i as i32 / 21));
        c.image(&format!("unit_c/{}/{}", cx.color, slug(&d.id)), x, y);
        // отряд чужой культуры — затемнён
        if d.culture_only.is_some() && !known.contains(&u) {
            c.image("punits/black", x, y);
        }
        if have.contains(&u) {
            c.image("passets/tick", x + 15, y + 15);
        }
        if cx.ui.unit == Some(u) {
            chosen = Some((x, y));
        }
        let mut tip = cx.texts.tip(&d.id);
        if tip.title.is_empty() {
            tip.title = d.name.clone();
        }
        for (l, _) in &mut tip.lines {
            *l = plain(l);
        }
        c.hit(IRect::new(x, y, 31, 31), Some(Act::Unit(u)), || tip);
    }
    if let Some((x, y)) = chosen {
        sel_frame(c, cx, "passets/frame-anim", 40, 42, x, y);
    }
}

fn draw_buildings(c: &mut Canvas<Act>, cx: &Cx) {
    c.image("pbuildings/background", 0, 0);
    for (i, (pic, x, w, sheet, key)) in [
        ("military", 268, 119, 82, "elui_group1"),
        ("town", 350, 117, 78, "elui_group2"),
        ("advanced", 428, 117, 97, "elui_group3"),
    ]
    .into_iter()
    .enumerate()
    {
        let _ = w;
        let r = IRect::new(x, 0, sheet, 39);
        sheet_button(
            c,
            &format!("pbuildings/{pic}"),
            r,
            cx.ui.tab == i,
            Act::Tab(i),
            cx.texts.tip(key),
        );
    }
    let Some(me) = cx.w.player else { return };
    let mut chosen = None;
    for (i, b) in tab_buildings(cx.t, cx.ui.tab).enumerate() {
        let (x, y) = (8 + 64 * (i as i32 % 12), 41 + 40 * (i as i32 / 12));
        c.building(b, 0, x, y);
        let have = cx.w.kingdoms[me]
            .provinces
            .iter()
            .any(|&p| cx.w.province(p).is_some_and(|p| p.town.has(b)));
        if have {
            c.image("passets/tick", x + 45, y + 23);
        }
        if cx.ui.picked_building() == Some(b) {
            chosen = Some((x, y));
        }
        let d = &cx.t.buildings[b];
        let tip = Tip::new(d.name.clone(), plain(&d.description));
        c.hit(IRect::new(x, y, 64, 40), Some(Act::Building(b)), || tip);
    }
    if let Some((x, y)) = chosen {
        sel_frame(c, cx, "pbuildings/frame-anim", 72, 50, x, y);
    }
}
