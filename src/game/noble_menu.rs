//! Двор на верхней панели (`top_toolbar.in2 [kingdom_nobility]`) и его выпадающие меню — как в
//! оригинале, без отдельного окна. Щелчок по рыцарю роняет полоску приказов (`menu_nobles`,
//! `Defs/Knights/menu.in2`), по пустому месту — короля, принцев и «нанять рыцаря»
//! (`menu_royal_members`), затем полоску должностей (`menu_royal_assign`). Приказы, которым нужна
//! провинция или держава, открывают список под портретом.
//!
//! Места постоянные: рыцарь остаётся там, куда его наняли, пустые места не сдвигаются.

use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;

use super::advantages::Toasts;
use super::army::{SelectedArmy, strat_of};
use super::court::KnightTablesRes;
use super::family::FamilyTablesRes;
use super::load::{GameData, Session};
use super::map::MapCam;
use super::orig::{
    BLACK, Canvas, Hit, OrigArt, OrigDraw, OrigTexts, Surface, Tip, TipOut, WHITE, hit_at, rgb,
    spawn_panel, upper_first,
};
use super::parts::Names;
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::Fonts;
use super::town::model::action_error_ru;
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind, Z_WINDOW};
use crate::data::politmap::ProvinceId;
use crate::data::screens::IRect;
use crate::sim::army::{Army, ArmyState, BattleKind};
use crate::sim::court::{COURT_SLOTS, Knight, KnightId, RoyalRole, Special, Task};
use crate::sim::knights::{KnightTables, profession_key};
use crate::sim::knights_world::can_govern;
use crate::sim::spies::{MissionId, Outcome};
use crate::sim::tables::{Faith, Profession};
use crate::sim::goods::TradeMode;
use crate::sim::{SimTables, SimWorld};
use crate::view::{Place, virtual_to_world};

/// Места на верхней панели: 9 × (59 + 1) от (244, 23), высота 74.
pub const BAR: IRect = IRect::new(244, 23, 600, 74);
const STEP: i32 = 60;
/// Верх полосок меню.
const MENU_Y: i32 = 82;
/// Список: место под портретом, строки, видимых строк.
const LIST: (i32, i32) = (209, 262);
const LIST_Y: i32 = 132;
const ROW: i32 = 27;
const ROWS: usize = 8;

/// Кто занимает место: рыцарь или чужой пленник (по времени заключения и имени).
#[derive(Clone, PartialEq, Eq, Debug)]
enum Key {
    Knight(KnightId),
    Prisoner(u64, String),
}

/// Постоянные места двора игрока; `next` — куда сядет следующий новый рыцарь.
#[derive(Resource, Default, Debug)]
pub struct Seats {
    at: [Option<Key>; COURT_SLOTS],
    next: Option<usize>,
}

impl Seats {
    /// Убрать ушедших, посадить новых.
    fn sync(&mut self, w: &SimWorld, k: usize) {
        let c = &w.kingdoms[k].court;
        let now: Vec<Key> = c
            .knights
            .keys()
            .map(|&id| Key::Knight(id))
            .chain(
                c.prisoners
                    .iter()
                    .map(|p| Key::Prisoner(p.since_ms, p.knight.name.clone())),
            )
            .collect();
        for s in &mut self.at {
            if s.as_ref().is_some_and(|x| !now.contains(x)) {
                *s = None;
            }
        }
        for x in now {
            if self.at.iter().flatten().any(|s| *s == x) {
                continue;
            }
            let want = self.next.take().filter(|&i| self.at[i].is_none());
            if let Some(i) = want.or_else(|| self.at.iter().position(Option::is_none)) {
                self.at[i] = Some(x);
            }
        }
    }

    fn who(&self, w: &SimWorld, k: usize, i: usize) -> Option<Who> {
        match self.at[i].as_ref()? {
            Key::Knight(id) => Some(Who::Knight(*id)),
            Key::Prisoner(ms, name) => w.kingdoms[k]
                .court
                .prisoners
                .iter()
                .position(|p| p.since_ms == *ms && p.knight.name == *name)
                .map(Who::Prisoner),
        }
    }

    fn of(&self, id: KnightId) -> Option<usize> {
        self.at.iter().position(|s| *s == Some(Key::Knight(id)))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Who {
    Knight(KnightId),
    Prisoner(usize),
}

/// Кого назначают на место.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cand {
    Hire,
    Royal(RoyalRole),
}

/// Для чего открыт список.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pick {
    /// Где появится новый полководец.
    Place(Cand),
    Governor(KnightId),
    Trade(KnightId),
    Infiltrate(KnightId),
    Mission(KnightId, MissionId),
    /// Папа при нашем дворе: отлучение.
    Excommunicate,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Menu {
    Orders { who: Who, at: Option<IVec2> },
    Members,
    Posts(Cand),
    Pick(Pick),
}

/// Открытое меню двора и место, под которым оно висит.
#[derive(Resource, Default, Debug)]
pub struct NobleMenu {
    open: Option<(usize, Menu)>,
    scroll: usize,
}

impl NobleMenu {
    /// Меню приказов рыцаря в точке `at` (портреты маршала и наместника на панели города).
    pub fn toggle(&mut self, id: KnightId, at: IVec2) {
        let m = Menu::Orders {
            who: Who::Knight(id),
            at: Some(at),
        };
        self.open = if self.open.is_some_and(|(_, x)| x == m) {
            None
        } else {
            Some((0, m))
        };
        self.scroll = 0;
    }

    fn set(&mut self, seat: usize, m: Menu) {
        self.open = Some((seat, m));
        self.scroll = 0;
    }
}

#[derive(Clone, PartialEq, Debug)]
enum Act {
    Slot(usize),
    Member(Cand),
    Post(Profession),
    Order(String),
    Row(Target),
    Scroll(bool),
    Cancel,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    Province(ProvinceId),
    Kingdom(usize),
}

#[derive(Resource, Default)]
struct Hits {
    bar: Vec<Hit<Act>>,
    menu: Vec<Hit<Act>>,
}

#[derive(Component)]
struct BarRoot;

#[derive(Component)]
struct MenuRoot;

pub struct NobleMenuPlugin;

impl Plugin for NobleMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NobleMenu>()
            .init_resource::<Seats>()
            .init_resource::<Hits>()
            .add_systems(Startup, spawn)
            .add_systems(
                Update,
                (
                    input
                        .after(super::ui::ui_clicks)
                        .before(super::castle::CastleInput)
                        .before(super::map::map_input),
                    follow
                        .after(super::castle::CastleInput)
                        .before(super::ui::refresh_windows)
                        .before(OrigDraw),
                    draw.in_set(OrigDraw),
                ),
            );
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        BarRoot,
        super::screen::At(Place::Top),
        Surface::default(),
        Transform::from_translation(
            virtual_to_world(Vec2::ZERO).extend(super::hud::Z_HUD + 3.0),
        ),
        Visibility::Inherited,
    ));
    let z = Z_WINDOW + 2.0 * WinKind::ALL.len() as f32 + 6.0;
    spawn_panel(
        &mut commands,
        WinKind::Court,
        IRect::new(0, 0, 1, 1),
        z,
        MenuRoot,
    );
}

/// Меню живёт, пока открыто его окно (Esc и центральные диалоги закрывают) и есть о ком говорить.
fn follow(
    world: Option<Res<SimWorldRes>>,
    mut open: ResMut<OpenWindows>,
    mut menu: ResMut<NobleMenu>,
    mut seats: ResMut<Seats>,
    mut shown: Local<bool>,
) {
    let Some(world) = world else { return };
    let Some(k) = world.player else { return };
    seats.bypass_change_detection().sync(&world, k);
    if *shown && !open.is_open(WinKind::Court) {
        menu.open = None;
    }
    let c = &world.kingdoms[k].court;
    let gone = menu.open.is_some_and(|(_, m)| match m {
        Menu::Orders { who, .. } => match who {
            Who::Knight(id) => c.get(id).is_none(),
            Who::Prisoner(i) => i >= c.prisoners.len(),
        },
        Menu::Pick(
            Pick::Governor(id)
            | Pick::Trade(id)
            | Pick::Infiltrate(id)
            | Pick::Mission(id, _),
        ) => c.get(id).is_none(),
        _ => false,
    });
    if gone {
        menu.open = None;
    }
    let want = menu.open.is_some();
    if want && !open.is_open(WinKind::Court) {
        open.open(WinKind::Court);
    } else if !want {
        open.close(WinKind::Court);
    }
    *shown = want;
}

// ---------------------------------------------------------------------------------------------
// что можно
// ---------------------------------------------------------------------------------------------

fn trading(w: &SimWorld, k: usize, id: KnightId) -> bool {
    w.kingdoms[k].routes.iter().any(|r| r.merchant == id)
}

fn abroad(kn: &Knight) -> bool {
    matches!(
        kn.task,
        Task::Infiltrating { .. } | Task::Infiltrated { .. }
    )
}

/// Приказы полоски: имя и доступность; неуместные не показываются.
fn orders(
    w: &SimWorld,
    t: &SimTables,
    kt: &KnightTables,
    k: usize,
    id: KnightId,
) -> Vec<(String, bool)> {
    let Some(kn) = w.kingdoms[k].court.get(id) else {
        return Vec::new();
    };
    let list: Vec<String> = if matches!(kn.task, Task::Infiltrated { .. }) {
        let mut v = w.spy_orders(kt, k, id).to_vec();
        if !v.iter().any(|o| o == "defect") {
            v.push("defiltrate_spy".into());
        }
        v
    } else {
        kt.orders(kn).to_vec()
    };
    let gov = w.governed_by(k, id);
    let busy = trading(w, k, id);
    let free = kn.at_court() && gov.is_none() && !busy;
    let books = w.kingdoms[k].treasury.books;
    list.into_iter()
        .filter_map(|o| {
            let on = match o.as_str() {
                "assign_governor" => (can_govern(kn) && free).then_some(true),
                "take_governor" => gov.is_some().then_some(true),
                "trade" => free.then(|| !partners(w, k).is_empty()),
                "stop_trade" => busy.then_some(true),
                "educate" => kt
                    .educate_cost(kn)
                    .filter(|_| kn.at_court())
                    .map(|c| books >= c),
                "exile" => (!kn.royal && kn.at_court()).then_some(true),
                "back_to_court" => (kn.royal && kn.at_court()).then_some(true),
                "convert" => {
                    let p = gov.filter(|&p| w.conversion_of(p).is_none())?;
                    w.convert_quote(t, p).ok().map(|q| {
                        let tr = &w.kingdoms[k].treasury;
                        tr.gold >= q.cost.gold && tr.piety >= q.cost.piety
                    })
                }
                "adopt" => w.adopt_quote(t, gov?).ok().map(|c| books >= c),
                "infiltrate_spy" => kn.at_court().then_some(true),
                "defiltrate_spy" => abroad(kn).then_some(true),
                "goto" => (w.armies.led_by(k, id).is_some() || spied_town(w, k, id).is_some())
                    .then_some(true),
                "withdraw" => Some(true),
                "preach_crusade" if kn.profession == Profession::Marshal => None,
                "excomunicate" if kn.special == Special::Pope => Some(true),
                "get_out_of_my_court" => Some(true),
                "abandon_prisoner" => Some(true),
                "offer_ransom_prisoner" => {
                    ransom(w, t, kt, k, id).map(|g| w.kingdoms[k].treasury.gold >= g)
                }
                m => MissionId::parse(m).map(|m| {
                    if m.needs_third() {
                        !thirds(w, t, kt, k, id, m).is_empty()
                    } else {
                        w.mission_odds(t, kt, k, id, m, None).is_ok()
                    }
                }),
            };
            on.map(|e| (o, e))
        })
        .collect()
}

/// Приказы над чужим пленником.
fn prisoner_orders(w: &SimWorld, kt: &KnightTables, k: usize, i: usize) -> Vec<(String, bool)> {
    let p = &w.kingdoms[k].court.prisoners[i];
    let known = p.origin.filter(|_| p.revealed).map(|o| o.0);
    kt.prisoner_orders()
        .iter()
        .map(|o| {
            let on = match o.as_str() {
                "declare_war_prisoner" => known.is_some_and(|o| !w.at_war(k, o)),
                "ask_ransom_prisoner" => known.is_some(),
                _ => true,
            };
            (o.clone(), on)
        })
        .collect()
}

/// Город, где личина нашего шпиона — наместник.
fn spied_town(w: &SimWorld, k: usize, id: KnightId) -> Option<ProvinceId> {
    let (e, puppet) = w.spy_cover(k, id)?;
    w.governed_by(e, puppet)
}

/// Цена, которую просят за нашего рыцаря в плену.
fn ransom(w: &SimWorld, t: &SimTables, kt: &KnightTables, k: usize, id: KnightId) -> Option<i64> {
    let (by, i) = w.jail_of_knight(k, id)?;
    Some(w.spy_ransom_price(t, kt, &w.kingdoms[by].court.prisoners[i]))
}

/// Партнёры со свободным торговым путём.
fn partners(w: &SimWorld, k: usize) -> Vec<usize> {
    (0..w.kingdoms.len())
        .filter(|&o| o != k && w.has_trade(k, o))
        .filter(|&o| !w.kingdoms[k].routes.iter().any(|r| r.partner == o))
        .collect()
}

fn thirds(
    w: &SimWorld,
    t: &SimTables,
    kt: &KnightTables,
    k: usize,
    id: KnightId,
    m: MissionId,
) -> Vec<usize> {
    (0..w.kingdoms.len())
        .filter(|&o| w.alive(o) && w.mission_odds(t, kt, k, id, m, Some(o)).is_ok())
        .collect()
}

/// Строки списка в порядке имён: цель, имя, доход.
fn rows(
    cx: &Cx,
    pick: Pick,
) -> Vec<(Target, String, Option<i64>)> {
    let (w, k) = (cx.w, cx.k);
    let own = |free: bool| -> Vec<Target> {
        w.provinces_of(k)
            .into_iter()
            .filter(|&p| !free || w.province(p).is_some_and(|p| p.governor.is_none()))
            .map(Target::Province)
            .collect()
    };
    let list: Vec<Target> = match pick {
        Pick::Place(_) => own(false),
        Pick::Governor(_) => own(true),
        Pick::Trade(_) => partners(w, k).into_iter().map(Target::Kingdom).collect(),
        Pick::Infiltrate(_) => (0..w.kingdoms.len())
            .filter(|&o| o != k && w.alive(o))
            .map(Target::Kingdom)
            .collect(),
        Pick::Mission(id, m) => thirds(w, cx.t, cx.kt, k, id, m)
            .into_iter()
            .map(Target::Kingdom)
            .collect(),
        Pick::Excommunicate => (0..w.kingdoms.len())
            .filter(|&o| o != k && w.alive(o) && w.catholic_realm(o) && !w.excommunicated(o))
            .map(Target::Kingdom)
            .collect(),
    };
    let mut v: Vec<_> = list
        .into_iter()
        .map(|x| {
            let (name, gold) = match x {
                Target::Province(p) => (cx.names.realm(p, "base"), None),
                Target::Kingdom(o) => (
                    cx.names.kingdom(o, "base"),
                    match pick {
                        Pick::Trade(id) => w.kingdoms[k]
                            .court
                            .get(id)
                            .map(|kn| w.route_profit(cx.t, k, o, kn.stars)),
                        _ => None,
                    },
                ),
            };
            (x, upper_first(&name), gold)
        })
        .collect();
    v.sort_by(|a, b| a.1.cmp(&b.1));
    v
}

/// Где член семьи: в запасе (номер), при дворе или его нет.
enum Seat {
    Reserve(usize),
    Court(KnightId),
    Missing,
}

fn royal(w: &SimWorld, k: usize, r: RoyalRole) -> Seat {
    let c = &w.kingdoms[k].court;
    if let Some(i) = c.reserve.iter().position(|x| x.royal_role == Some(r)) {
        return Seat::Reserve(i);
    }
    c.knights
        .iter()
        .find(|(_, x)| x.royal_role == Some(r))
        .map_or(Seat::Missing, |(&id, _)| Seat::Court(id))
}

// ---------------------------------------------------------------------------------------------
// ввод
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn input(
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    pointer: Res<UiPointer>,
    hits: Res<Hits>,
    (kt, tables, session, world): (
        Option<Res<KnightTablesRes>>,
        Option<Res<SimTablesRes>>,
        Option<ResMut<Session>>,
        Option<ResMut<SimWorldRes>>,
    ),
    (mut open, mut menu, mut seats, mut selected, mut cam): (
        ResMut<OpenWindows>,
        ResMut<NobleMenu>,
        ResMut<Seats>,
        ResMut<SelectedArmy>,
        ResMut<MapCam>,
    ),
    mut toasts: ResMut<Toasts>,
    data: Option<Res<GameData>>,
    pm: Option<Res<super::load::Politmap>>,
    scene: Option<Res<super::battle_view::Scene>>,
) {
    let turn: f32 = wheel.read().map(|e| e.y).sum();
    if turn != 0.0 && matches!(menu.open, Some((_, Menu::Pick(_)))) {
        let s = menu.scroll as i32 - turn.signum() as i32;
        menu.scroll = s.max(0) as usize;
    }
    // боевой вид закрывает рамку с полоской двора (Q25)
    if scene.is_some_and(|s| s.battle.is_some()) {
        return;
    }
    if buttons.just_pressed(MouseButton::Right) && menu.open.is_some() {
        menu.open = None;
        buttons.clear_just_pressed(MouseButton::Right);
        return;
    }
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let (Some(kt), Some(tables), Some(mut session), Some(mut world), Some(v)) =
        (kt, tables, session, world, pointer.at(Place::Top))
    else {
        return;
    };
    let hit = menu
        .open
        .and_then(|_| hit_at(&hits.menu, v))
        .or_else(|| hit_at(&hits.bar, v).filter(|_| !open.center_open()));
    let Some(hit) = hit else {
        // щелчок мимо закрывает меню, но панели города достаётся
        menu.open = None;
        return;
    };
    let Some(act) = hit.act.clone() else {
        buttons.clear_just_pressed(MouseButton::Left);
        return;
    };
    buttons.clear_just_pressed(MouseButton::Left);
    let Some(k) = world.player else { return };
    let t: &SimTables = &tables;
    let kt: &KnightTables = &kt;
    let seat = menu.open.map_or(0, |(s, _)| s);
    let here = session
        .selected
        .filter(|p| world.province(*p).is_some_and(|p| p.owner == Some(k)));
    let mut fail = |e: String| toasts.push(e, false);
    match act {
        Act::Cancel => menu.open = None,
        Act::Scroll(down) => {
            menu.scroll = if down {
                menu.scroll + 1
            } else {
                menu.scroll.saturating_sub(1)
            };
        }
        Act::Slot(i) => {
            let m = match seats.who(&world, k, i) {
                Some(who) => Menu::Orders { who, at: None },
                None => Menu::Members,
            };
            let same = menu.open.is_some_and(|(s, x)| {
                s == i
                    && match (x, m) {
                        (Menu::Orders { who: a, .. }, Menu::Orders { who: b, .. }) => a == b,
                        (Menu::Orders { .. }, _) | (_, Menu::Orders { .. }) => false,
                        _ => true,
                    }
            });
            if same {
                menu.open = None;
            } else {
                menu.set(i, m);
            }
        }
        Act::Member(c) => menu.set(seat, Menu::Posts(c)),
        Act::Post(prof) => {
            let Some((_, Menu::Posts(c))) = menu.open else {
                return;
            };
            // полководец появляется в выбранной провинции
            if prof == Profession::Marshal && world.provinces_of(k).len() > 1 {
                menu.set(seat, Menu::Pick(Pick::Place(c)));
                return;
            }
            menu.open = None;
            seats.next = Some(seat);
            if let Err(e) = employ(&mut world, t, kt, k, c, prof, here) {
                seats.next = None;
                fail(e);
            }
        }
        Act::Row(target) => {
            let Some((_, Menu::Pick(p))) = menu.open else {
                return;
            };
            menu.open = None;
            let r = match (p, target) {
                (Pick::Place(c), Target::Province(id)) => {
                    seats.next = Some(seat);
                    employ(&mut world, t, kt, k, c, Profession::Marshal, Some(id))
                }
                (Pick::Governor(n), Target::Province(id)) => world
                    .appoint_governor(t, id, Some(n))
                    .map_err(|e| action_error_ru(&e)),
                (Pick::Trade(n), Target::Kingdom(o)) => world
                    .open_trade_route(t, k, o, n, TradeMode::Gold)
                    .map_err(|e| action_error_ru(&e)),
                (Pick::Infiltrate(n), Target::Kingdom(o)) => world
                    .send_spy(t, k, n, o)
                    .map(|_| ())
                    .map_err(|e| action_error_ru(&e)),
                (Pick::Mission(n, m), Target::Kingdom(o)) => {
                    mission(&mut world, t, kt, k, n, m, Some(o))
                }
                (Pick::Excommunicate, Target::Kingdom(o)) => world
                    .excommunicate(t, k, o)
                    .map(|_| ())
                    .map_err(|e| e.text_ru()),
                _ => Ok(()),
            };
            if let Err(e) = r {
                seats.next = None;
                fail(e);
            }
        }
        Act::Order(o) => {
            let Some((_, Menu::Orders { who, .. })) = menu.open else {
                return;
            };
            let id = match who {
                Who::Knight(id) => id,
                Who::Prisoner(i) => {
                    menu.open = None;
                    if let Err(e) = prisoner_order(&mut world, t, kt, k, i, &o) {
                        fail(e);
                    }
                    return;
                }
            };
            // список висит под портретом, даже если меню открыто с панели города
            let seat = seats.of(id).unwrap_or(seat);
            let pick = match o.as_str() {
                "assign_governor" => Some(Pick::Governor(id)),
                "trade" => Some(Pick::Trade(id)),
                "infiltrate_spy" => Some(Pick::Infiltrate(id)),
                "excomunicate" if world.own_pope(k) == Some(id) => Some(Pick::Excommunicate),
                m => MissionId::parse(m)
                    .filter(|m| m.needs_third())
                    .map(|m| Pick::Mission(id, m)),
            };
            if let Some(p) = pick {
                menu.set(seat, Menu::Pick(p));
                return;
            }
            menu.open = None;
            if o == "goto" {
                if let Some(a) = world.armies.led_by(k, id) {
                    session.political = false;
                    selected.0 = Some(a.id);
                    if a.in_town {
                        session.selected = Some(a.province);
                        open.open(WinKind::Castle);
                    } else {
                        open.open(WinKind::Army);
                    }
                    cam.0.center_on(strat_of(a.pos));
                } else if let Some(p) = spied_town(&world, k, id)
                    && let Some((data, pm)) = data.as_deref().zip(pm.as_deref())
                    && let Some(info) = data.world.province(p)
                {
                    session.selected = Some(p);
                    cam.0.center_on(super::map::province_point(
                        info,
                        session.political,
                        pm,
                    ));
                }
                return;
            }
            if let Err(e) = knight_order(&mut world, t, kt, k, id, &o) {
                fail(e);
            }
        }
    }
}

/// Нанять рыцаря или назначить члена семьи.
fn employ(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
    k: usize,
    c: Cand,
    prof: Profession,
    at: Option<ProvinceId>,
) -> Result<(), String> {
    let r = match c {
        Cand::Hire => w.hire_knight(t, kt, k, prof, 0, at),
        Cand::Royal(r) => match royal(w, k, r) {
            Seat::Reserve(i) => w.assign_royal(t, k, i, prof),
            _ => return Ok(()),
        },
    };
    let id = r.map_err(|e| action_error_ru(&e))?;
    // полководец выходит у города выбранной провинции, а не у столицы, как стартовый
    if let (Profession::Marshal, Some(p)) = (prof, at) {
        let _ = w.create_army(t, kt, k, id, p);
    }
    Ok(())
}

fn mission(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
    k: usize,
    id: KnightId,
    m: MissionId,
    third: Option<usize>,
) -> Result<(), String> {
    let o: Outcome = w
        .spy_mission(t, kt, k, id, m, third)
        .map_err(|e| action_error_ru(&e))?;
    info!("шпионы: миссия {} → {o:?}", m.key());
    Ok(())
}

fn knight_order(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
    k: usize,
    id: KnightId,
    o: &str,
) -> Result<(), String> {
    let royal = w.kingdoms[k].court.get(id).is_some_and(|kn| kn.royal);
    let gov = w.governed_by(k, id);
    let r = match o {
        "exile" | "get_out_of_my_court" => w.exile(t, k, id).map(|_| ()),
        "back_to_court" if royal => w.recall_royal(t, k, id),
        "back_to_court" | "withdraw" => w.back_to_court(t, k, id),
        "educate" => w.educate(t, kt, k, id).map(|_| ()),
        "take_governor" => match gov {
            Some(p) => w.appoint_governor(t, p, None),
            None => Ok(()),
        },
        "stop_trade" => w.stop_trade(t, k, id),
        "defiltrate_spy" => w.defiltrate(t, k, id),
        "offer_ransom_prisoner" => w.spy_offer_ransom(t, kt, k, id).map(|_| ()),
        "abandon_prisoner" => w.abandon_prisoner(t, k, id).map(|_| ()),
        "convert" => {
            return gov.map_or(Ok(()), |p| {
                w.start_conversion(t, p).map(|_| ()).map_err(|e| e.text_ru())
            });
        }
        "adopt" => {
            return gov.map_or(Ok(()), |p| {
                w.adopt_population(t, p).map(|_| ()).map_err(|e| e.text_ru())
            });
        }
        m => {
            return MissionId::parse(m).map_or(Ok(()), |m| mission(w, t, kt, k, id, m, None));
        }
    };
    r.map_err(|e| action_error_ru(&e))
}

fn prisoner_order(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
    k: usize,
    i: usize,
    o: &str,
) -> Result<(), String> {
    match o {
        "torture_prisoner" => w.spy_torture(t, k, i).map(|_| ()),
        "declare_war_prisoner" => w.declare_war_prisoner(t, k, i).map(|_| ()),
        "ask_ransom_prisoner" => w.spy_ask_ransom(t, kt, k, i).map(|_| ()),
        "free_prisoner" => w.free_prisoner(t, k, i),
        "execute_prisoner" => w.execute_prisoner(t, k, i).map(|_| ()),
        _ => Ok(()),
    }
    .map_err(|e| action_error_ru(&e))
}

// ---------------------------------------------------------------------------------------------
// рисование
// ---------------------------------------------------------------------------------------------

struct Cx<'a> {
    w: &'a SimWorld,
    t: &'a SimTables,
    kt: &'a KnightTables,
    texts: &'a OrigTexts,
    names: Names<'a>,
    k: usize,
}

fn faith_ru(f: Faith) -> &'static str {
    match f {
        Faith::Catholic => "католичество",
        Faith::Orthodox => "православие",
        Faith::Muslim => "ислам",
        Faith::Pagan => "язычество",
    }
}

/// Значок маршала на портрете и ключ строки состояния `cmddescr`.
pub fn marshal_state(w: &SimWorld, a: &Army) -> (&'static str, &'static str) {
    if let ArmyState::InBattle(b) = a.state
        && let Some(b) = w.armies.battles.get(&b)
    {
        let attacker = b.attackers.contains(&a.id);
        let (foes, foe_k) = if attacker {
            (&b.defenders, b.defender_kingdom)
        } else {
            (&b.attackers, b.attacker_kingdom)
        };
        let rebel = foes
            .iter()
            .filter_map(|x| w.armies.get(*x))
            .find_map(|x| x.rebel);
        let foe = match rebel {
            Some(r) if r.loyalist => 2,
            Some(_) => 1,
            None if foe_k.is_none() => 1,
            None => 0,
        };
        let of = |v: [&'static str; 3]| v[foe];
        return match b.kind {
            BattleKind::Sea => ("army_atsea_battle", "m_sea_battle"),
            BattleKind::Siege if attacker => ("army_sg_castle", "m_siege_attacker"),
            BattleKind::Siege => (
                "army_sg_castle",
                of([
                    "m_siege_defender_army",
                    "m_siege_defender_rebels",
                    "m_siege_defender_loyals",
                ]),
            ),
            BattleKind::TownAssault if attacker => ("army_battle", "m_assault_attacker"),
            BattleKind::TownAssault => (
                "army_battle",
                of([
                    "m_assault_defender_army",
                    "m_assault_defender_rebels",
                    "m_assault_defender_loyals",
                ]),
            ),
            BattleKind::Plunder if foes.is_empty() => ("army_battle", "m_plunder_attacker"),
            BattleKind::Plunder => (
                "army_battle",
                of([
                    "m_plunder_attacker_army",
                    "m_plunder_attacker_rebels",
                    "m_plunder_attacker_loyals",
                ]),
            ),
            kind => (
                match kind {
                    BattleKind::CampAssault if !attacker => "army_camp_battle",
                    BattleKind::FortifiedCampAssault if !attacker => "army_fortf_battle",
                    _ => "army_battle",
                },
                of([
                    "m_ofbattle_army",
                    "m_ofbattle_rebels",
                    "m_ofbattle_loyals",
                ]),
            ),
        };
    }
    if a.in_town {
        return ("army_castle", "m_deployed");
    }
    if a.at_sea {
        return ("army_atsea", "m_sailing");
    }
    match a.state {
        ArmyState::Marching => ("army_move", "m_marshing"),
        ArmyState::Camping { .. } => ("army_camp", "m_camping"),
        ArmyState::Fortified { .. } => ("army_fortf", "m_fortified"),
        _ => ("", "m_idle"),
    }
}

impl Cx<'_> {
    fn kn(&self, id: KnightId) -> Option<&Knight> {
        self.w.kingdoms[self.k].court.get(id)
    }

    fn town(&self, p: ProvinceId) -> String {
        self.names
            .data
            .world
            .province(p)
            .and_then(|x| x.town.as_ref())
            .and_then(|t| self.kt.text(&format!("eu_towns;{}", t.to_lowercase())))
            .map_or_else(|| self.names.realm(p, "base"), str::to_owned)
    }

    /// Держава и провинция, о которых говорит состояние рыцаря.
    fn place(&self, id: KnightId, kn: &Knight) -> (Option<usize>, Option<ProvinceId>) {
        let (w, k) = (self.w, self.k);
        match kn.task {
            Task::Infiltrating { target, .. } | Task::Infiltrated { target, .. } => {
                return (Some(target), spied_town(w, k, id));
            }
            Task::Imprisoned { by } => return (Some(by), None),
            Task::Court => {}
        }
        if let Some(r) = w.kingdoms[k].routes.iter().find(|r| r.merchant == id) {
            return (Some(r.partner), None);
        }
        if let Some(a) = w.armies.led_by(k, id) {
            let foe = match a.state {
                ArmyState::InBattle(b) => w.armies.battles.get(&b).and_then(|b| {
                    if b.attackers.contains(&a.id) {
                        b.defender_kingdom
                    } else {
                        b.attacker_kingdom
                    }
                }),
                _ => None,
            };
            let owner = w.province(a.province).and_then(|p| p.owner);
            return (foe.or(owner), Some(a.province));
        }
        (None, w.governed_by(k, id))
    }

    /// Теги строк о рыцаре.
    fn tag(&self, id: Option<KnightId>, kn: &Knight, name: &str, case: &str) -> Option<String> {
        let (w, k) = (self.w, self.k);
        let cased = |s: String| if case == "cap" { upper_first(&s) } else { s };
        let c = if case == "cap" { "base" } else { case };
        let n = if name == "NAME" { "NOBLE" } else { name };
        if let Some(s) = self.kt.knight_tag(kn, n, c) {
            return Some(cased(s));
        }
        let id = id?;
        let (who, at) = self.place(id, kn);
        Some(cased(match name {
            "KINGDOM" => self.names.kingdom(who.unwrap_or(k), c),
            "PRISONERKINGDOM" => self.names.kingdom(who?, c),
            "KINGHOOD" => self.names.kinghood(who?, c),
            "REALM" => self.names.realm(at?, c),
            "TOWN" => self.town(at?),
            "GOLD" => w.route_profit(self.t, k, who?, kn.stars).to_string(),
            "PARAM" => ransom(w, self.t, self.kt, k, id)?.to_string(),
            "RELIGION" => faith_ru(w.province(at?)?.faith).into(),
            "PLAYERRELIGION" => faith_ru(w.kingdoms[k].religion.faith()).into(),
            _ => self.puppet(id, name, c)?,
        }))
    }

    /// Теги личины нашего шпиона при чужом дворе.
    fn puppet(&self, id: KnightId, name: &str, c: &str) -> Option<String> {
        let (e, puppet) = self.w.spy_cover(self.k, id)?;
        let face = self.w.kingdoms[e].court.get(puppet)?;
        let gov = self.w.governed_by(e, puppet);
        Some(match name {
            "PUPPETTITLE" | "PUPPETWORKTITLE" => self.kt.work_title(face, c),
            "PUPPETNAME" => self.kt.full_name(face),
            "PUPPETKINGDOM" | "INFKINGDOM" => self.names.kingdom(e, c),
            "INFKINGTITLE" => self.names.king_title(e, c),
            "INFTOWN" => self.town(gov?),
            "INFREALM" => self.names.realm(gov?, c),
            _ => return None,
        })
    }

    /// «Князь Алексей, Торговец» и строка состояния.
    fn knight_tip(&self, id: KnightId, kn: &Knight) -> Tip {
        let (w, k) = (self.w, self.k);
        let gov = w.governed_by(k, id);
        let key = match kn.task {
            Task::Infiltrating { .. } => "s_inflitrating",
            Task::Infiltrated { .. } => "s_infiltrated",
            Task::Imprisoned { .. } => "pr_theirprisoner",
            Task::Court => match kn.profession {
                _ if kn.special == Special::Pope => "po_idle",
                _ if kn.special == Special::Patriarch => "pa_idle",
                Profession::Marshal => w
                    .armies
                    .led_by(k, id)
                    .map_or("idle", |a| marshal_state(w, a).1),
                _ if gov.is_some_and(|p| w.conversion_of(p).is_some()) => "c_converting",
                _ if gov.is_some() => "govern",
                Profession::Spy => "s_idle",
                Profession::Merchant if trading(w, k, id) => "t_trading",
                _ => "idle",
            },
        };
        let raw = self.kt.text(&format!("cmddescr;{key}")).unwrap_or_default();
        Tip::new(self.title(kn), raw)
            .fill(|n, c| self.tag(Some(id), kn, n, c))
            .at_top()
    }

    fn title(&self, kn: &Knight) -> String {
        format!(
            "{}, {}",
            upper_first(&self.kt.full_name(kn)),
            upper_first(&self.kt.work_title(kn, "base"))
        )
    }

    /// Подсказка приказа `ui_help;<приказ>`.
    fn order_tip(&self, order: &str, kn: &Knight, tag: impl Fn(&str, &str) -> Option<String>) -> Tip {
        let mut t = self
            .texts
            .tip(order)
            .fill(|n, c| self.tag(None, kn, n, c).or_else(|| tag(n, c)))
            .at_top();
        t.title = upper_first(t.title.trim());
        t
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    (art, fonts, texts): (Res<OrigArt>, Option<Res<Fonts>>, Res<OrigTexts>),
    (data, session, tables, kt, ft, world): (
        Option<Res<GameData>>,
        Option<Res<Session>>,
        Option<Res<SimTablesRes>>,
        Option<Res<KnightTablesRes>>,
        Option<Res<FamilyTablesRes>>,
        Option<Res<SimWorldRes>>,
    ),
    open: Res<OpenWindows>,
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut menu: ResMut<NobleMenu>,
    seats: Res<Seats>,
    mut hits: ResMut<Hits>,
    mut tip: ResMut<TipOut>,
    bar: Single<(Entity, &mut Surface), (With<BarRoot>, Without<MenuRoot>)>,
    drop: Single<
        (Entity, &mut Surface, &mut UiWindow, &mut Transform),
        (With<MenuRoot>, Without<BarRoot>),
    >,
) {
    let (Some(fonts), Some(data), Some(_), Some(t), Some(kt), Some(world)) =
        (fonts, data, session, tables, kt, world)
    else {
        return;
    };
    let Some(k) = world.player else { return };
    if scene.is_some_and(|s| s.battle.is_some()) {
        hits.bar.clear();
        hits.menu.clear();
        return;
    }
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
        k,
    };
    let down = buttons.pressed(MouseButton::Left);
    let (menu_root, mut menu_surface, mut win, mut tf) = drop.into_inner();
    let on_menu = menu.open.is_some()
        && pointer
            .at(Place::Top)
            .is_some_and(|v| win.rect.contains(v.x, v.y));

    let (root, mut surface) = bar.into_inner();
    let cursor = pointer
        .at(Place::Top)
        .filter(|_| !on_menu && !open.center_open());
    let mut c = Canvas::new(&art, &fonts, (0, 0), cursor, down);
    draw_bar(&mut c, &cx, &seats, &menu);
    if let Some(x) = c.tip.take() {
        tip.0 = Some(x);
    }
    hits.bar = c.finish(&mut commands, root, &mut surface);

    let Some((seat, m)) = menu.open.filter(|_| open.is_open(WinKind::Court)) else {
        hits.menu.clear();
        return;
    };
    // меню не заходит на колонку города
    let left = if open.is_open(WinKind::Town) { 250 } else { 4 };
    let mid = BAR.x + seat as i32 * STEP + 29;
    let under = |w: i32, h: i32| IRect::new((mid - w / 2).clamp(left, 1020 - w), MENU_Y, w, h);
    let (list, r) = match m {
        Menu::Orders { who, at } => {
            let list = match who {
                Who::Knight(id) => orders(&world, &t, &kt, k, id),
                Who::Prisoner(i) => prisoner_orders(&world, &kt, k, i),
            };
            let w = strip_w(list.len());
            let r = at.map_or(under(w, 56), |p| IRect::new(p.x, p.y, w, 56));
            (list, r)
        }
        Menu::Posts(_) => (Vec::new(), under(strip_w(6), 56)),
        Menu::Members => (Vec::new(), under(190, 56)),
        Menu::Pick(_) => {
            let x = (mid - 12 - LIST.0 / 2).clamp(left - 4, 1020 - LIST.0);
            (Vec::new(), IRect::new(x, LIST_Y, LIST.0, LIST.1))
        }
    };
    if win.rect != r {
        win.rect = r;
        let p = virtual_to_world(Vec2::new(r.x as f32, r.y as f32));
        tf.translation = p.extend(tf.translation.z);
    }
    let mut c = Canvas::new(&art, &fonts, (r.x, r.y), pointer.at(Place::Top), down);
    match m {
        Menu::Orders { who, .. } => draw_orders(&mut c, &cx, who, &list),
        Menu::Members => draw_members(&mut c, &cx),
        Menu::Posts(cand) => draw_posts(&mut c, &cx, cand),
        Menu::Pick(p) => draw_pick(&mut c, &cx, p, &mut menu.bypass_change_detection().scroll),
    }
    // вся полоска ловит щелчки
    c.hits.insert(0, Hit { rect: r, act: None });
    if let Some(x) = c.tip.take() {
        tip.0 = Some(x);
    }
    hits.menu = c.finish(&mut commands, menu_root, &mut menu_surface);
}

/// Ширина полоски `back_N`.
fn strip_w(n: usize) -> i32 {
    n.max(1) as i32 * 36 + 12
}

fn draw_bar(c: &mut Canvas<Act>, cx: &Cx, seats: &Seats, menu: &NobleMenu) {
    for i in 0..COURT_SLOTS {
        let (x, y) = (BAR.x + i as i32 * STEP, BAR.y);
        let r = IRect::new(x, y, 59, 66);
        match seats.who(cx.w, cx.k, i) {
            Some(Who::Knight(id)) => {
                let Some(kn) = cx.kn(id) else { continue };
                c.knight(cx.kt, kn, x, y);
                badges(c, cx, id, kn, x, y);
                c.hit(r, Some(Act::Slot(i)), || cx.knight_tip(id, kn));
            }
            Some(Who::Prisoner(p)) => {
                let pr = &cx.w.kingdoms[cx.k].court.prisoners[p];
                c.knight(cx.kt, &pr.knight, x, y);
                c.part("marshals/cage", IRect::new(0, 8 * 54, 53, 54), x + 3, y + 6);
                c.hit(r, Some(Act::Slot(i)), || {
                    let kn = &pr.knight;
                    let raw = cx.kt.text("cmddescr;pr_ourprisoner").unwrap_or_default();
                    Tip::new(cx.title(kn), raw)
                        .fill(|n, k| cx.tag(None, kn, n, k))
                        .at_top()
                });
            }
            None => {
                let cand = menu.open.filter(|(s, _)| *s == i).and_then(|(_, m)| match m {
                    Menu::Posts(c) | Menu::Pick(Pick::Place(c)) => Some(c),
                    _ => None,
                });
                let on = menu.open.is_some_and(|(s, m)| s == i && m == Menu::Members);
                if let Some(cand) = cand {
                    let face = match cand {
                        Cand::Hire => None,
                        Cand::Royal(r) => match royal(cx.w, cx.k, r) {
                            Seat::Reserve(n) => {
                                Some(cx.w.kingdoms[cx.k].court.reserve[n].portrait)
                            }
                            _ => None,
                        },
                    };
                    face_at(c, face, x + 5, y + 2, None);
                    c.part("marshals/frame", IRect::new(0, 0, 59, 66), x, y);
                } else if on || c.hover(r) {
                    c.part("marshals/empty", IRect::new(59, 0, 59, 66), x, y);
                }
                c.hit(r, Some(Act::Slot(i)), || cx.texts.tip("noble_place").at_top());
            }
        }
    }
}

/// Портрет 50 × 63 (или в размере `size`); без лица — силуэт.
fn face_at(c: &mut Canvas<Act>, face: Option<u16>, x: i32, y: i32, size: Option<(i32, i32)>) {
    match face {
        Some(p) => {
            let [sx, sy, w, h] = super::court::portrait_src(p, false);
            let src = Some(IRect::new(sx, sy, w, h));
            c.image_ex("ui/court/portraits_normal", src, x, y, size, WHITE);
        }
        None => c.image_ex("faces/normal_absent", None, x, y, size, WHITE),
    }
}

/// Значки на портрете: состояние маршала, наместник, торговля, засылка, плен.
fn badges(c: &mut Canvas<Act>, cx: &Cx, id: KnightId, kn: &Knight, x: i32, y: i32) {
    let (w, k) = (cx.w, cx.k);
    let period = w.period;
    let partner = |c: &mut Canvas<Act>, o: usize| {
        c.shield(cx.names.data, period, o, false, x, y + 38);
    };
    match kn.task {
        Task::Imprisoned { .. } => c.image("marshals/prisoner", x + 3, y + 1),
        Task::Infiltrating { target, .. } | Task::Infiltrated { target, .. } => partner(c, target),
        Task::Court => {
            if let Some(r) = w.kingdoms[k].routes.iter().find(|r| r.merchant == id) {
                partner(c, r.partner);
                c.image("world/coin_s", x + 33, y + 43);
            }
            if w.governed_by(k, id).is_some() {
                c.image("marshals/governor_castle", x + 31, y + 41);
            } else if let Some(a) = w.armies.led_by(k, id) {
                let (name, _) = marshal_state(w, a);
                match name {
                    "" => {}
                    // эти значки меньше — 26 × 26
                    "army_fortf" | "army_sg_castle" => {
                        c.image(&format!("marshals/{name}"), x + 34, y + 45);
                    }
                    _ => c.image(&format!("marshals/{name}"), x + 31, y + 41),
                }
            }
        }
    }
}

fn draw_orders(c: &mut Canvas<Act>, cx: &Cx, who: Who, list: &[(String, bool)]) {
    c.image(&format!("noble/back_{}", list.len().clamp(1, 10)), 0, 0);
    let (id, kn) = match who {
        Who::Knight(id) => match cx.kn(id) {
            Some(kn) => (Some(id), kn),
            None => return,
        },
        Who::Prisoner(i) => (None, &cx.w.kingdoms[cx.k].court.prisoners[i].knight),
    };
    for (i, (o, on)) in list.iter().enumerate() {
        let r = IRect::new(6 + 36 * i as i32, 14, 33, 33);
        let act = Act::Order(o.clone());
        c.button(&format!("noble/actions/{o}"), r, 4, false, *on, act, || {
            // отзыв купца, от которого портятся отношения, — с предупреждением (`x:4f6c50`)
            let anger = (id.filter(|_| o == "stop_trade"))
                .and_then(|id| cx.w.merchant_recall_cost(cx.t, cx.k, id));
            let key = if anger.is_some() { "stop_trade_rel" } else { o };
            cx.order_tip(key, kn, |n, k| match (n, who) {
                ("RELATION", _) => anger.map(|a| a.1.to_string()),
                ("TKINGDOM", _) => anger.map(|a| cx.names.kingdom(a.0, k)),
                ("COST", Who::Knight(id)) => Some(cost_line(cx, id, o)),
                ("PARAM", Who::Prisoner(i)) => {
                    let p = &cx.w.kingdoms[cx.k].court.prisoners[i];
                    Some(cx.w.spy_ransom_price(cx.t, cx.kt, p).to_string())
                }
                ("KINGDOM", Who::Prisoner(i)) => {
                    let p = &cx.w.kingdoms[cx.k].court.prisoners[i];
                    let o = p.origin.filter(|_| p.revealed)?.0;
                    Some(cx.names.kingdom(o, k))
                }
                _ => cx.tag(id, kn, n, k),
            })
        });
    }
}

/// Цена приказа клирика в заголовке подсказки.
fn cost_line(cx: &Cx, id: KnightId, o: &str) -> String {
    let Some(p) = cx.w.governed_by(cx.k, id) else {
        return String::new();
    };
    match o {
        "convert" => cx.w.convert_quote(cx.t, p).map_or_else(
            |_| String::new(),
            |q| format!("({} золотых, {} веры)", q.cost.gold, q.cost.piety),
        ),
        "adopt" => cx
            .w
            .adopt_quote(cx.t, p)
            .map_or_else(|_| String::new(), |b| format!("({b} книг)")),
        _ => String::new(),
    }
}

fn draw_members(c: &mut Canvas<Act>, cx: &Cx) {
    c.image("noble/back_rmembers", 0, 0);
    for (i, x) in [8, 47, 80, 113].into_iter().enumerate() {
        let role = if i == 0 {
            RoyalRole::King
        } else {
            RoyalRole::Prince(i as u8 - 1)
        };
        let r = IRect::new(x, 12, 28, 34);
        let court = &cx.w.kingdoms[cx.k].court;
        let (kn, free) = match royal(cx.w, cx.k, role) {
            Seat::Reserve(n) => (&court.reserve[n], true),
            Seat::Court(id) => (court.get(id).unwrap(), false),
            Seat::Missing => {
                c.hit(r, None, || cx.texts.tip("royalmenu_prince_miss").at_top());
                continue;
            }
        };
        let [sx, sy, w, h] = super::court::portrait_src(kn.portrait, false);
        let dim = if free { WHITE } else { rgb(110, 110, 110) };
        let src = Some(IRect::new(sx, sy, w, h));
        c.image_ex("ui/court/portraits_normal", src, x + 2, 14, Some((24, 30)), dim);
        let f = c.frame_of(r, 4, false, free);
        c.part("noble/sel_frame", IRect::new(f * 28, 0, 28, 34), x, 12);
        let crown = if i == 0 { "king" } else { "prince" };
        c.image(&format!("noble/crown_{crown}"), x - if i == 0 { 5 } else { 4 }, 8);
        let act = free.then_some(Act::Member(Cand::Royal(role)));
        c.hit(r, act, || {
            let key = format!("royalmenu_{crown}_{}", if free { "enbl" } else { "dsbl" });
            let tag = |n: &str, k: &str| {
                let n = match n {
                    "KINGTITLE" => "TITLE",
                    "KINGNAME" => "NAME",
                    n => n,
                };
                match n {
                    "KINGDOM" => Some(cx.names.kingdom(cx.k, k)),
                    n => cx.tag(None, kn, n, k),
                }
            };
            let mut t = cx.texts.tip(&key).fill(tag).at_top();
            t.title = upper_first(t.title.trim());
            t
        });
    }
    let r = IRect::new(153, 12, 28, 34);
    c.button(
        "noble/hire_knight",
        r,
        4,
        false,
        true,
        Act::Member(Cand::Hire),
        || cx.texts.tip("royalmenu_hire_knight").at_top(),
    );
}

/// Должности в порядке `[no_sel]`.
const POSTS: [Profession; 6] = [
    Profession::Marshal,
    Profession::Spy,
    Profession::Merchant,
    Profession::Cleric,
    Profession::Landlord,
    Profession::Builder,
];

fn draw_posts(c: &mut Canvas<Act>, cx: &Cx, cand: Cand) {
    c.image("noble/back_6", 0, 0);
    let gold = cx.w.kingdoms[cx.k].treasury.gold;
    for (i, p) in POSTS.into_iter().enumerate() {
        let r = IRect::new(6 + 36 * i as i32, 14, 33, 33);
        let name = format!("promote_{}", profession_key(p));
        let on = cand != Cand::Hire || gold >= crate::sim::court::hire_cost(cx.t, p);
        c.button(
            &format!("noble/actions/{name}"),
            r,
            4,
            false,
            on,
            Act::Post(p),
            || cx.texts.tip(&name).at_top(),
        );
    }
}

fn draw_pick(c: &mut Canvas<Act>, cx: &Cx, pick: Pick, scroll: &mut usize) {
    const GOLD: Color = rgb(214, 186, 138);
    let list = rows(cx, pick);
    *scroll = (*scroll).min(list.len().saturating_sub(ROWS));
    c.nine("tile/pick", IRect::new(0, 0, LIST.0, LIST.1), 30);
    let font = "mon_cor_14";
    let shadow = Some(BLACK);
    for (i, (x, name, gold)) in list.iter().skip(*scroll).take(ROWS).enumerate() {
        let r = IRect::new(8, 7 + ROW * i as i32, LIST.0 - 16, ROW);
        let color = if c.hover(r) { WHITE } else { GOLD };
        match *x {
            Target::Kingdom(o) => {
                c.shield(cx.names.data, cx.w.period, o, false, 1, r.y - 3);
                c.left(name.clone(), font, color, shadow, r, 19);
            }
            Target::Province(_) => c.label(name.clone(), font, color, shadow, r),
        }
        if let Some(g) = gold {
            let n = g.to_string();
            let w = c.fonts.measure(font, &n) as i32;
            c.left(n, font, WHITE, shadow, r, 138);
            c.image("world/coin_s", r.x + 138 + w + 4, r.y + 4);
        }
        c.hit(r, Some(Act::Row(*x)), Tip::default);
    }
    if list.len() > ROWS {
        let up = IRect::new(LIST.0 - 32, 8, 23, 22);
        let dn = IRect::new(LIST.0 - 32, 7 + ROW * ROWS as i32 - 23, 23, 22);
        let more = *scroll + ROWS < list.len();
        c.button("aud/arrow_up", up, 4, false, *scroll > 0, Act::Scroll(false), Tip::default);
        c.button("aud/arrow_down", dn, 4, false, more, Act::Scroll(true), Tip::default);
    }
    let r = IRect::new(LIST.0 - 78, 230, 66, 20);
    let s = super::orig::plain(&cx.texts.one("pick_realm;cancel"));
    let color = if c.hover(r) { WHITE } else { rgb(235, 235, 225) };
    c.label(s, font, color, shadow, r);
    c.hit(r, Some(Act::Cancel), Tip::default);
}
