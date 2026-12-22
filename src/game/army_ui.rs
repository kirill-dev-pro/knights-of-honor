//! Панели армии оригинала поверх ядра `crate::sim::army*`.
//!
//! * **Своя армия** (`bottom_army_world.in2`, [`WinKind::Army`]): маршал с навыками и опытом, боевой дух,
//!   машины и отряды (расформировать — крестик на ячейке), где стоит, обоз и девять приказов.
//! * **Чужая армия** (`bottom_army_enemy.in2`): гербы, численность, полководец, держава и отношение к ней.
//! * **Лагерь наёмников** (`bottom_army_mercenary.in2`, [`WinKind::Camp`]), и наём, когда к лагерю
//!   подошёл свой маршал (`pick_mercenary_squad.in2`, [`WinKind::Hire`]).
//!
//! Наём и гарнизон — в панели города (`castle.rs`). Армии маршалов: у каждого маршала при дворе без
//! армии — армия у столицы ([`auto_armies`]), бонусы навыков пересчитываются каждый кадр.

use bevy::prelude::*;

use crate::view::Place;
use super::army::{ArmyUi, SelectedArmy, err_text, give_order};
use super::court::{KnightTablesRes, portrait_src};
use super::family::FamilyTablesRes;
use super::load::GameData;
use super::orig::{
    BLACK, Canvas, Hit, OrigArt, OrigDraw, OrigTexts, Surface, Tip, TipOut, WHITE, hit_at, rgb,
    spawn_panel, upper_first,
};
use super::parts::{self, Names, slug};
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, Fonts};
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind, Z_WINDOW};
use crate::data::screens::IRect;
use crate::sim::army::{ARMY_ENGINES, ARMY_SQUADS, Army, ArmyState, CampId, MPX, Order, Squad};
use crate::sim::army_world::SquadRef;
use crate::sim::court::{RoyalRole, Task};
use crate::sim::knights::{MAX_SKILLS, Skill};
use crate::sim::tables::Profession;
use crate::sim::{SimTables, SimWorld};

/// Начало раскладок панели армии (`wndrectwh = 0,580,1024,200`).
const ORIGIN: (i32, i32) = (0, 580);
/// Непрозрачные части панели своей армии.
const OWN: [IRect; 4] = [
    IRect::new(0, 617, 184, 151),
    IRect::new(184, 660, 611, 108),
    IRect::new(596, 640, 199, 128),
    IRect::new(648, 624, 147, 144),
];
const CAMP: IRect = IRect::new(0, 622, 785, 146);
const HIRE: IRect = IRect::new(201, 415, 441, 258);
const SLOT: i32 = 41;
/// Цвет надписей на тёмном камне.
const CREAM: Color = rgb(248, 243, 204);

/// Лагерь наёмников, выбранный щелчком.
#[derive(Resource, Default, Debug)]
pub struct SelectedCamp(pub Option<CampId>);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Order(Order),
    /// Машина (`true`) или отряд.
    Slot(bool, usize),
    Disband(bool, usize),
    Bars,
    Filter(usize),
    Skills,
    Learn(Skill),
    Hire(CampId, usize),
}

/// Что показывают ячейки отрядов: кнопки ряда `sub_back`.
#[derive(Resource, Debug)]
struct Bars {
    open: bool,
    /// Номер кнопки: опыт, выносливость, стрелы, здоровье, дух.
    kind: usize,
    /// Выбор нового навыка.
    skills: bool,
}

impl Default for Bars {
    fn default() -> Self {
        Self {
            open: false,
            kind: 3,
            skills: false,
        }
    }
}

#[derive(Resource, Default)]
struct Hits {
    panel: Vec<Hit<Act>>,
    hire: Vec<Hit<Act>>,
}

#[derive(Component)]
struct ArmyRoot;
#[derive(Component)]
struct CampRoot;
#[derive(Component)]
struct HireRoot;

pub struct ArmyUiPlugin;

/// Системы панели армии (после них — панель боя Q15, `battle_ui.rs`).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArmyUiSet;

impl Plugin for ArmyUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedArmy>()
            .init_resource::<SelectedCamp>()
            .init_resource::<ArmyUi>()
            .init_resource::<Bars>()
            .init_resource::<Hits>()
            .add_systems(Startup, spawn)
            .add_systems(
                Update,
                (
                    super::army_map::install_army_map,
                    auto_armies,
                    super::army::drop_lost_selection,
                    super::army::army_cycle,
                    panel_input,
                )
                    .chain()
                    .in_set(ArmyUiSet)
                    .after(super::ui::ui_clicks),
            )
            .add_systems(
                Update,
                (
                    camp_follow
                        .after(super::map::map_input)
                        .before(super::ui::refresh_windows)
                        .before(OrigDraw),
                    (draw, draw_camp).in_set(OrigDraw),
                ),
            );
    }
}

fn spawn(mut commands: Commands) {
    let z = Z_WINDOW + 2.0 * WinKind::ALL.len() as f32;
    let full = IRect::new(ORIGIN.0, ORIGIN.1, 1024, 188);
    let root = spawn_panel(&mut commands, WinKind::Army, full, z, ArmyRoot);
    // мышь занимают только непрозрачные части
    for (i, rect) in OWN.into_iter().enumerate() {
        let w = UiWindow {
            kind: WinKind::Army,
            rect,
            close: None,
        };
        if i == 0 {
            commands.entity(root).insert(w);
        } else {
            commands.spawn(w);
        }
    }
    spawn_panel(&mut commands, WinKind::Camp, CAMP, z, CampRoot);
    spawn_panel(&mut commands, WinKind::Hire, HIRE, z + 2.0, HireRoot);
}

// ---------------------------------------------------------------------------------------------
// армии маршалов
// ---------------------------------------------------------------------------------------------

/// Маршал при дворе игрока без армии выводит её у столицы (или в первой своей провинции); бонусы навыков
/// маршалов — заново каждый кадр (навык мог быть выучен в окне двора).
fn auto_armies(
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let (Some(tables), Some(kt), Some(mut world)) = (tables, kt, world) else {
        return;
    };
    let w = world.bypass_change_detection();
    if w.army_map().is_empty() {
        return;
    }
    let mut todo = Vec::new();
    // только держава игрока: у ИИ своих приказов армиям пока нет (слой ИИ), а стоящая армия
    // ест со склада столицы
    for (k, kd) in w.kingdoms.iter().enumerate() {
        if Some(k) != w.player {
            continue;
        }
        for (&id, kn) in &kd.court.knights {
            if kn.profession == Profession::Marshal
                && kn.task == Task::Court
                && kn.spy_of.is_none()
                && w.armies.led_by(k, id).is_none()
            {
                let home = kd
                    .capital
                    .filter(|&p| w.province(p).is_some_and(|x| x.owner == Some(k)));
                let home = home.or_else(|| {
                    w.provinces
                        .iter()
                        .position(|p| p.owner == Some(k))
                        .map(|i| (i + 1) as crate::data::politmap::ProvinceId)
                });
                if let Some(p) = home {
                    todo.push((k, id, p));
                }
            }
        }
    }
    let changed = !todo.is_empty();
    for (k, id, p) in todo {
        if let Err(e) = w.create_army(&tables, &kt, k, id, p) {
            warn!("армия маршала {id} державы {k}: {e:?}");
        }
    }
    w.refresh_army_bonuses(&kt);
    // Q15: снимки боевых навыков маршалов и отложенный опыт маршалам после боёв
    w.refresh_battle_edges(&kt);
    if changed {
        world.set_changed();
    }
}

// ---------------------------------------------------------------------------------------------
// ввод
// ---------------------------------------------------------------------------------------------

/// Лагерь, у которого стоит армия с маршалом.
fn camp_near(w: &SimWorld, t: &SimTables, a: &Army) -> Option<CampId> {
    if a.marshal.is_none() || a.in_town || a.is_marching() || a.in_battle().is_some() {
        return None;
    }
    let r = (t.army.c.plunder_radius * MPX) as f64;
    w.armies
        .camps
        .iter()
        .map(|c| {
            let (dx, dy) = (c.pos[0] - a.pos[0], c.pos[1] - a.pos[1]);
            (c.id, (dx as f64).hypot(dy as f64))
        })
        .filter(|(_, d)| *d <= r)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Наём открыт, пока выбранный маршал стоит у лагеря; ушедший лагерь закрывает свою панель.
fn camp_follow(
    world: Option<Res<SimWorldRes>>,
    tables: Option<Res<SimTablesRes>>,
    selected: Res<SelectedArmy>,
    mut camp: ResMut<SelectedCamp>,
    mut bars: ResMut<Bars>,
    mut open: ResMut<OpenWindows>,
) {
    let (Some(w), Some(t)) = (world, tables) else {
        return;
    };
    if open.is_open(WinKind::Camp) {
        if !camp.0.is_some_and(|c| w.armies.camp(c).is_some()) {
            camp.0 = None;
            open.close(WinKind::Camp);
        }
    } else if camp.0.is_some() {
        camp.0 = None;
    }
    let own = open.is_open(WinKind::Army).then_some(()).and_then(|()| {
        let a = w.armies.get(selected.0?)?;
        (a.owner.is_some() && a.owner == w.player).then_some(a)
    });
    if own.is_none() && bars.skills {
        bars.skills = false;
    }
    let near = own.and_then(|a| camp_near(&w, &t, a)).is_some();
    if near != open.is_open(WinKind::Hire) {
        if near {
            open.open(WinKind::Hire);
        } else {
            open.close(WinKind::Hire);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn panel_input(
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    hits: Res<Hits>,
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    selected: Res<SelectedArmy>,
    open: Res<OpenWindows>,
    mut ui: ResMut<ArmyUi>,
    mut bars: ResMut<Bars>,
) {
    if !buttons.just_pressed(MouseButton::Left) || !open.is_open(WinKind::Army) {
        return;
    }
    let (Some(t), Some(kt), Some(mut w), Some(id), Some(v)) =
        (tables, kt, world, selected.0, pointer.at(Place::BottomLeft))
    else {
        return;
    };
    let hit = open
        .is_open(WinKind::Hire)
        .then(|| hit_at(&hits.hire, v))
        .flatten()
        .or_else(|| hit_at(&hits.panel, v));
    let Some(act) = hit.and_then(|h| h.act) else {
        return;
    };
    buttons.clear_just_pressed(MouseButton::Left);
    let Some((Some(k), m)) = w.armies.get(id).map(|a| (a.owner, a.marshal)) else {
        return;
    };
    if Some(k) != w.player {
        return;
    }
    let res = match act {
        Act::Order(o) => {
            give_order(&mut w, &t, id, o, &mut ui);
            return;
        }
        Act::Slot(engine, i) => {
            let s = Some((engine, i));
            ui.squad = if ui.squad == s { None } else { s };
            return;
        }
        Act::Bars => {
            bars.open = !bars.open;
            return;
        }
        Act::Filter(i) => {
            bars.kind = i;
            return;
        }
        Act::Skills => {
            bars.skills = !bars.skills;
            return;
        }
        Act::Learn(s) => {
            if let Some(m) = m {
                let _ = w.learn_skill(&kt, k, m, s);
            }
            return;
        }
        Act::Disband(engine, i) => {
            ui.squad = None;
            w.disband_squad(squad_at(id, engine, i))
        }
        Act::Hire(c, i) => w.hire_mercenary(&t, id, c, i).map(|_| ()),
    };
    if let Err(e) = res {
        info!("армия {id}: {}", err_text(&e));
    }
}

fn squad_at(id: crate::sim::army::ArmyId, engine: bool, i: usize) -> SquadRef {
    if engine {
        SquadRef::Engine(id, i)
    } else {
        SquadRef::Army(id, i)
    }
}

// ---------------------------------------------------------------------------------------------
// рисование
// ---------------------------------------------------------------------------------------------

struct Cx<'a> {
    w: &'a SimWorld,
    t: &'a SimTables,
    kt: &'a KnightTablesRes,
    texts: &'a OrigTexts,
    names: Names<'a>,
    a: &'a Army,
}

impl Cx<'_> {
    fn tip(&self, key: &str) -> Tip {
        self.names
            .tip(self.texts, key, self.a.owner, Some(self.a.province))
    }

    fn knight(&self) -> Option<&crate::sim::court::Knight> {
        let k = self.a.owner?;
        self.w.kingdoms[k].court.get(self.a.marshal?)
    }
}

/// Боевой дух армии на шкале 0…10: у сытой гвардии маршала дома в 1.05 — 7.
fn morale(a: &Army, t: &SimTables) -> i64 {
    let n = a.squads.len() as i64;
    let units: i64 = a.squads.iter().map(|s| t.army.def(s.unit).morale).sum();
    (7 + units / n.max(1) - if a.hungry { 4 } else { 0 }).clamp(0, 10)
}

fn draw_morale(c: &mut Canvas<Act>, cx: &Cx, x: i32, y: i32, key: &str) {
    let m = morale(cx.a, cx.t) as i32;
    // цвета `morale.in2 [drawing]`
    let color = match m {
        ..=2 => rgb(215, 50, 10),
        3..=5 => rgb(240, 170, 15),
        6..=8 => rgb(200, 210, 10),
        9 => rgb(10, 220, 30),
        _ => rgb(110, 250, 20),
    };
    for i in 0..10 {
        let r = IRect::new(x + 1 + i * 8, y, 7, 9);
        c.fill(r, if i < m { color } else { BLACK });
    }
    c.hit(IRect::new(x, y, 110, 12), None, || cx.tip(key));
}

/// Картинка места: поле, лагерь, форт, корабль; на ней — численность.
fn draw_place(c: &mut Canvas<Act>, a: &Army, x: i32, y: i32) {
    let name = match a.state {
        _ if a.at_sea => "army/army_onship",
        ArmyState::Camping { .. } => "army/army_camp",
        ArmyState::Fortified { .. } => "army/army_fort",
        _ => "army/army_outside",
    };
    c.image(name, x, y);
}

fn soldiers(cx: &Cx) -> String {
    let all = || cx.a.squads.iter().chain(&cx.a.engines);
    let men: u32 = all().map(|s| s.men).sum();
    let size: u32 = all().map(|s| cx.t.army.def(s.unit).size).sum();
    if men == 0 {
        cx.texts.one("enemyarmy;no_soldiers")
    } else {
        format!("{}: {men}/{size}", cx.texts.one("enemyarmy;soldiers"))
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    (art, fonts, texts): (Res<OrigArt>, Option<Res<Fonts>>, Res<OrigTexts>),
    (data, tables, kt, ft, world): (
        Option<Res<GameData>>,
        Option<Res<SimTablesRes>>,
        Option<Res<KnightTablesRes>>,
        Option<Res<FamilyTablesRes>>,
        Option<Res<SimWorldRes>>,
    ),
    open: Res<OpenWindows>,
    selected: Res<SelectedArmy>,
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    (ui, bars): (Res<ArmyUi>, Res<Bars>),
    mut hits: ResMut<Hits>,
    mut tip: ResMut<TipOut>,
    panel: Single<(Entity, &mut Surface), (With<ArmyRoot>, Without<HireRoot>)>,
    hire: Single<(Entity, &mut Surface), (With<HireRoot>, Without<ArmyRoot>)>,
) {
    let (Some(fonts), Some(data), Some(t), Some(kt), Some(world)) =
        (fonts, data, tables, kt, world)
    else {
        return;
    };
    let army = selected.0.and_then(|id| world.armies.get(id));
    let Some(a) = army.filter(|_| open.is_open(WinKind::Army)) else {
        if !hits.panel.is_empty() {
            *hits = Hits::default();
        }
        return;
    };
    let cx = Cx {
        w: &world,
        t: &t,
        kt: &kt,
        texts: &texts,
        names: Names {
            data: &data,
            ft: ft.as_deref().map(|f| &f.0),
            w: &world,
        },
        a,
    };
    let down = buttons.pressed(MouseButton::Left);
    let hiring = open.is_open(WinKind::Hire);
    let on_hire = hiring && pointer.at(Place::BottomLeft).is_some_and(|v| HIRE.contains(v.x, v.y));
    let (root, mut surface) = panel.into_inner();
    let cursor = pointer.at(Place::BottomLeft).filter(|_| !on_hire);
    let mut c = Canvas::new(&art, &fonts, ORIGIN, cursor, down);
    let own = a.owner.is_some() && a.owner == world.player;
    if own {
        draw_own(&mut c, &cx, &ui, &bars);
    } else {
        draw_enemy(&mut c, &cx);
    }
    if let Some(x) = c.tip.take() {
        tip.0 = Some(x);
    }
    hits.panel = c.finish(&mut commands, root, &mut surface);

    let (root, mut surface) = hire.into_inner();
    let camp = camp_near(&world, &t, a)
        .and_then(|id| world.armies.camp(id))
        .filter(|_| own && hiring);
    let Some(camp) = camp else {
        hits.hire.clear();
        return;
    };
    let mut c = Canvas::new(&art, &fonts, (HIRE.x, HIRE.y), pointer.at(Place::BottomLeft), down);
    c.image("army/hire_back", 0, 0);
    c.label(
        texts.one("wnd_mercenary;title"),
        "old_eng_14",
        BLACK,
        Some(rgb(180, 180, 180)),
        IRect::new(101, 8, 230, 26),
    );
    let gold = a.owner.map_or(0, |k| world.kingdoms[k].treasury.gold);
    let room = a.squads.len() < ARMY_SQUADS;
    for (i, s) in camp.squads.iter().take(16).enumerate() {
        let i32s = (i as i32 % 4, i as i32 / 4);
        let r = IRect::new(225 + i32s.0 * 46, 55 + i32s.1 * 43, SLOT, SLOT);
        let price = world.merc_price(&t, s);
        let ok = room && gold >= price;
        squad_icon(&mut c, &t, s, r, false, !ok);
        c.hit(r, ok.then_some(Act::Hire(camp.id, i)), || {
            merc_tip(&texts, &t, s, price, gold, room)
        });
    }
    if let Some(x) = c.tip.take() {
        tip.0 = Some(x);
    }
    hits.hire = c.finish(&mut commands, root, &mut surface);
}

fn merc_tip(texts: &OrigTexts, t: &SimTables, s: &Squad, price: i64, gold: i64, room: bool) -> Tip {
    let mut tip = parts::squad_tip(texts, t, s);
    tip.title = format!("{} ({price} золота)", tip.title);
    if !room {
        tip = tip.line("Нет свободных ячеек.", true);
    }
    if gold < price {
        tip = tip.line("Недостаточно золота.", true);
    }
    tip
}

/// Отряд 41 × 41 с полоской численности в рамке `frame_big`.
fn squad_icon(c: &mut Canvas<Act>, t: &SimTables, s: &Squad, r: IRect, on: bool, dark: bool) {
    let d = t.army.def(s.unit);
    let f = i32::from(dark);
    c.part(
        &format!("unit_m/{}", slug(&d.id)),
        IRect::new(0, f * SLOT, SLOT, SLOT),
        r.x,
        r.y,
    );
    let size = d.size.max(1);
    let full = (s.men * (SLOT as u32 - 4) / size).min(SLOT as u32 - 4) as i32;
    c.fill(
        IRect::new(r.x + 2, r.y + SLOT - 5, full, 3),
        parts::health_color(s.men, size),
    );
    let over = i32::from(on || c.hover(r));
    c.part(
        "castle/buy_army/frame_big",
        IRect::new(0, over * SLOT, SLOT, SLOT),
        r.x,
        r.y,
    );
}

fn draw_own(c: &mut Canvas<Act>, cx: &Cx, ui: &ArmyUi, bars: &Bars) {
    let (a, t) = (cx.a, cx.t);
    c.image("army/back", 0, 37);
    if let Some(kn) = cx.knight() {
        let [x, y, w, h] = portrait_src(kn.portrait, true);
        let src = IRect::new(x, y, w, h);
        c.part("ui/court/portraits_large", src, 6, 67);
        crown(c, kn.royal_role, -2, 155);
        c.hit(IRect::new(6, 67, 86, 106), None, || cx.tip("wa_marshal_icon"));
        let name = cx.kt.full_name(kn);
        let r = IRect::new(25, 42, 155, 22);
        c.left(name, "mon_cor_12", CREAM, Some(BLACK), r, 1);
        c.hit(r, None, || cx.tip("wa_marshal_name"));
        draw_marshal(c, cx, kn, bars);
    }
    if let Some(k) = a.owner {
        c.shield(cx.names.data, cx.w.period, k, false, 0, 40);
        c.hit(IRect::new(0, 40, 24, 30), None, || cx.tip("wa_shield"));
    }
    draw_morale(c, cx, 99, 176, "wa_morale_meter");

    // отряды и машины
    for (engine, n, y) in [(true, ARMY_ENGINES, 85), (false, ARMY_SQUADS, 129)] {
        let list = if engine { &a.engines } else { &a.squads };
        for (i, s) in list.iter().take(n).enumerate() {
            let r = IRect::new(193 + i as i32 * 44, y, SLOT, SLOT);
            let on = ui.squad == Some((engine, i));
            squad_icon(c, t, s, r, on, false);
            if bars.kind == 0 {
                let xp = s.xp.to_string();
                c.text(xp, "window", CREAM, Some(BLACK), r.x + 3, r.y + 2, Align::Left, None);
            }
            c.hit(r, Some(Act::Slot(engine, i)), || {
                parts::squad_tip(cx.texts, t, s)
            });
            if on || c.hover(r) {
                let b = IRect::new(r.x + SLOT - 19, r.y, 19, 19);
                c.button(
                    "army/disband",
                    b,
                    3,
                    false,
                    true,
                    Act::Disband(engine, i),
                    || cx.tip("wa_disband_squad"),
                );
            }
        }
    }
    // ряд показателей отрядов
    if bars.open {
        c.image("sel/sub_back", 423, 62);
        for (i, name) in ["xp", "stamina", "arrows", "health", "morale"]
            .into_iter()
            .enumerate()
        {
            let r = IRect::new(436 + i as i32 * 32, 56, 31, 31);
            let f = c.frame_of(r, 3, false, true);
            let row = i32::from(bars.kind == i);
            c.part(
                &format!("sel/but_{name}"),
                IRect::new(f * 31, row * 31, 31, 31),
                r.x,
                r.y,
            );
            c.hit(r, Some(Act::Filter(i)), Tip::default);
        }
    }
    let r = IRect::new(598, 64, 39, 39);
    let f = c.frame_of(r, 3, false, true);
    let src = IRect::new(f * 39, i32::from(bars.open) * 39, 39, 39);
    c.part("sel/showhide_but", src, r.x, r.y);
    c.hit(r, Some(Act::Bars), Tip::default);

    // где стоит, сколько солдат, обоз
    draw_place(c, a, 370, 89);
    c.hit(IRect::new(370, 89, 215, 38), None, || cx.tip("wea_curr_place"));
    let r = IRect::new(373, 111, 150, 18);
    c.left(soldiers(cx), "myr_10", WHITE, Some(BLACK), r, 0);
    c.hit(r, None, || cx.tip("wea_army_units_cnt"));
    c.image("army/food", 596, 112);
    let r = IRect::new(594, 154, 50, 20);
    let s = format!("{}/{}", a.food(), t.army.c.max_food);
    c.label(s, "window", CREAM, Some(BLACK), r);
    c.hit(IRect::new(594, 112, 50, 62), None, || cx.tip("wa_carried_food"));

    draw_orders(c, cx, ui);
}

/// Девять приказов 41 × 41 (кадры N, R, S, D).
fn draw_orders(c: &mut Canvas<Act>, cx: &Cx, ui: &ArmyUi) {
    let a = cx.a;
    let free = a.in_battle().is_none();
    let land = free && !a.at_sea;
    for (i, (name, order, on, tip)) in [
        ("move", Order::March, free, "move"),
        ("stop", Order::Stop, free, "stop"),
        ("camp", Order::Camp, land, "camp"),
        ("fortify", Order::Fortify, land && a.bonus.can_fortify, "fortify"),
        ("attack", Order::Attack, free, "fight"),
        ("siege", Order::Siege, land, "siege"),
        ("board", Order::BoardShip, land, "board"),
        ("land", Order::Land, free && a.at_sea, "land"),
        (
            "build_ship",
            Order::BuildShip,
            land && a.bonus.can_build_ships && !a.has_ship,
            "buildship",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let (x, y) = (653 + (i as i32 % 3) * 43, [48, 90, 133][i / 3]);
        c.button(
            &format!("order/{name}_bmp"),
            IRect::new(x, y, SLOT, SLOT),
            4,
            ui.pending == Some(order),
            on,
            Act::Order(order),
            || cx.tip(&format!("army_{tip}")),
        );
    }
}

fn crown(c: &mut Canvas<Act>, role: Option<RoyalRole>, x: i32, y: i32) {
    match role {
        Some(RoyalRole::King) => c.image("army_e/crown_king", x, y),
        Some(_) => c.image("army_e/crown_prince", x, y),
        None => {}
    }
}

/// Навыки маршала, очки опыта и полоска до следующего.
fn draw_marshal(c: &mut Canvas<Act>, cx: &Cx, kn: &crate::sim::court::Knight, bars: &Bars) {
    let (Some(k), Some(m)) = (cx.a.owner, cx.a.marshal) else {
        return;
    };
    let offers = cx.w.skill_choices(cx.kt, k, m);
    for i in 0..MAX_SKILLS {
        let r = IRect::new([98, 140][i / 3], [63, 101, 140][i % 3], 39, 33);
        // пустое место нарисовано на фоне; щелчок по нему при свободном очке — выбор нового навыка
        let Some((s, l)) = kn.skills.get(i).copied() else {
            let fresh = offers.iter().any(|s| kn.skill_level(*s) == 0);
            c.hit(r, fresh.then_some(Act::Skills), Tip::default);
            continue;
        };
        let up = offers.contains(&s);
        c.skill(Some((s, l)), r.x, r.y, up);
        c.hit(r, up.then_some(Act::Learn(s)), || parts::skill_tip(cx.kt, s, l));
    }
    let points = cx.w.skill_points(cx.kt, k, m);
    if points > 0 {
        c.part("army/goldstar", IRect::new(0, 0, 25, 24), 2, 165);
    } else {
        c.part("castle/goldstardisabled", IRect::new(0, 0, 25, 24), 2, 165);
    }
    c.hit(
        IRect::new(2, 165, 22, 25),
        (points > 0).then_some(Act::Skills),
        || cx.tip("wa_marshal_levels_icon"),
    );
    let r = IRect::new(22, 172, 18, 18);
    c.left(points.to_string(), "window", CREAM, Some(BLACK), r, 5);
    c.hit(r, None, || cx.tip("wa_marshal_levels_text"));
    let level = cx.kt.level_for_xp(kn.xp);
    let (lo, hi) = (cx.kt.xp_for_level(level), cx.kt.xp_for_level(level + 1));
    let part = (52 * kn.xp.saturating_sub(lo) / hi.saturating_sub(lo).max(1)).min(52) as i32;
    if part > 0 {
        c.part("army/progress_full", IRect::new(0, 0, part, 5), 39, 179);
    }
    c.hit(IRect::new(39, 176, 52, 10), None, || {
        cx.tip("wa_marshal_sk_points")
    });
    if bars.skills {
        let new = offers.into_iter().filter(|s| kn.skill_level(*s) == 0);
        for (i, s) in new.enumerate() {
            let r = IRect::new(6 + i as i32 * 42, 2, 39, 33);
            c.skill(Some((s, 1)), r.x, r.y, true);
            c.hit(r, Some(Act::Learn(s)), || parts::skill_tip(cx.kt, s, 0));
        }
    }
}

fn draw_enemy(c: &mut Canvas<Act>, cx: &Cx) {
    let (a, w) = (cx.a, cx.w);
    c.image("army_e/back", 0, 63);
    // у лоялистов — герб прежнего хозяина
    let patron = a.rebel.filter(|r| r.loyalist).and_then(|r| r.patron);
    if let Some(k) = a.owner.or(patron) {
        for x in [11, 709] {
            c.shield(cx.names.data, w.period, k, true, x, 85);
            c.hit(IRect::new(x, 85, 67, 83), None, || {
                cx.names.tip(cx.texts, "wea_shield", Some(k), None)
            });
        }
    }
    let r = IRect::new(100, 92, 248, 18);
    c.label(soldiers(cx), "myr_10", WHITE, Some(BLACK), r);
    c.hit(r, None, || cx.tip("wea_army_units_cnt"));
    draw_morale(c, cx, 178, 112, "wea_morale_meter");
    draw_place(c, a, 112, 132);
    c.hit(IRect::new(112, 132, 215, 38), None, || cx.tip("wea_curr_place"));

    let (name, title) = match (cx.knight(), a.rebel) {
        (Some(kn), _) => {
            let [x, y, w, h] = portrait_src(kn.portrait, true);
            let src = IRect::new(x, y, w, h);
            c.part("ui/court/portraits_large", src, 349, 68);
            crown(c, kn.royal_role, 341, 156);
            let r = IRect::new(421, 172, 18, 18);
            let level = cx.kt.level_for_xp(kn.xp).to_string();
            c.label(level, "window", CREAM, Some(BLACK), r);
            c.hit(r, None, || cx.tip("wea_marshal_levels_text"));
            let title = upper_first(&cx.kt.work_title(kn, "base"));
            (cx.kt.full_name(kn), title)
        }
        (None, Some(rebel)) => {
            let title = match (rebel.loyalist, rebel.patron) {
                (true, Some(k)) => loyalists(cx, k),
                _ => cx.texts.one("enemyarmy;rebel_loc"),
            };
            (cx.texts.one("rebels;caption"), title)
        }
        _ => (String::new(), String::new()),
    };
    c.hit(IRect::new(349, 68, 86, 106), None, || cx.tip("wea_marshal_icon"));
    let r = IRect::new(442, 87, 248, 18);
    c.label(title, "notices", CREAM, Some(BLACK), r);
    let r = IRect::new(442, 101, 248, 22);
    c.label(name, "mon_cor_14", WHITE, Some(BLACK), r);
    c.hit(r, None, || cx.tip("wea_marshal_name"));
    let (Some(k), Some(me)) = (a.owner, w.player) else {
        return;
    };
    let r = IRect::new(443, 128, 248, 25);
    let grey = Some(rgb(220, 220, 220));
    c.label(cx.names.kingdom(k, "base"), "mon_cor_14", BLACK, grey, r);
    c.hit(r, None, || cx.tip("wea_kingdom_name"));
    let (key, color) = if w.at_war(k, me) {
        ("state_war", rgb(190, 20, 20))
    } else if w.allied(k, me) {
        ("state_ally", rgb(0, 255, 0))
    } else {
        ("state_neutral", rgb(120, 120, 120))
    };
    let r = IRect::new(442, 152, 248, 18);
    let s = cx.texts.one(&format!("enemyarmy;{key}"));
    c.label(s, "myr_12", color, Some(BLACK), r);
    c.hit(r, None, || cx.tip("wea_kingdom_relation"));
}

fn loyalists(cx: &Cx, k: usize) -> String {
    let s = cx.texts.one("enemyarmy;rebel_loy");
    super::orig::expand(&s, 0, |n, case| cx.names.tag(Some(k), None, n, case))
}

/// Панель лагеря наёмников: отряды справа налево.
#[allow(clippy::too_many_arguments)]
fn draw_camp(
    mut commands: Commands,
    (art, fonts, texts): (Res<OrigArt>, Option<Res<Fonts>>, Res<OrigTexts>),
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    open: Res<OpenWindows>,
    camp: Res<SelectedCamp>,
    pointer: Res<UiPointer>,
    mut tip: ResMut<TipOut>,
    root: Single<(Entity, &mut Surface), With<CampRoot>>,
) {
    let (Some(fonts), Some(t), Some(w)) = (fonts, tables, world) else {
        return;
    };
    let Some(m) = camp
        .0
        .filter(|_| open.is_open(WinKind::Camp))
        .and_then(|id| w.armies.camp(id))
    else {
        return;
    };
    let mut c: Canvas<Act> = Canvas::new(&art, &fonts, (CAMP.x, CAMP.y), pointer.at(Place::BottomLeft), false);
    c.image("army/mercenary_back", 0, 0);
    let r = IRect::new(296, 16, 230, 26);
    let grey = Some(rgb(180, 180, 180));
    c.label(texts.one("wnd_mercenary;title"), "old_eng_18", BLACK, grey, r);
    let r = IRect::new(278, 56, 500, 26);
    let s = texts.one("wnd_mercenary;note");
    c.label(s, "mon_cor_14", CREAM, Some(BLACK), r);
    for (i, s) in m.squads.iter().take(16).enumerate() {
        let r = IRect::new(736 - i as i32 * 46, 87, SLOT, SLOT);
        squad_icon(&mut c, &t, s, r, false, false);
        c.hit(r, None, || parts::squad_tip(&texts, &t, s));
    }
    if let Some(x) = c.tip.take() {
        tip.0 = Some(x);
    }
    let (e, mut surface) = root.into_inner();
    c.finish(&mut commands, e, &mut surface);
}
