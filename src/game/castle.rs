//! Панель своего города (`bottom_wnd_castle_world.in2`, [`WinKind::Castle`]): кнопки «Строительство» и
//! «Настроения», гарнизон, маршал в городе с отрядами, машинами и обозом, склад, выход провинции — и её
//! диалоги ([`WinKind::Recruit`]): «Нанять армию», «Осадные машины», «Импорт редких товаров».
//!
//! Открывает щелчок по своему городу; если в нём маршал, он же выбран, и ПКМ по карте выводит его.

use bevy::prelude::*;

use super::army::{SelectedArmy, err_text};
use super::court::KnightTablesRes;
use super::advantages::Toasts;
use super::family::FamilyTablesRes;
use super::load::{GameData, Session};
use super::orig::{
    BLACK, Canvas, Hit, OrigArt, OrigDraw, OrigTexts, Surface, Tip, TipOut, WHITE, hit_at, rgb,
    spawn_panel, upper_first,
};
use super::parts::{self, Names, SQUAD, slug};
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, Fonts};
use super::town::{Page, TownTexts, TownUi};
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind, Z_WINDOW};
use crate::data::politmap::ProvinceId;
use crate::data::screens::IRect;
use crate::sim::army::{ARMY_ENGINES, ARMY_SQUADS, ArmyId, GARRISON_SLOTS, UnitId};
use crate::sim::army_world::{RecruitBlock, RecruitInto, RecruitOption, RecruitTab, SquadRef};
use crate::sim::knights::{MAX_SKILLS, Skill};
use crate::sim::tables::GoodId;
use crate::sim::{SimTables, SimWorld};
use crate::view::{Place as Board, virtual_to_world};

pub const PANEL: IRect = IRect::new(0, 566, 793, 202);
/// Непрозрачные части панели: стена, лента с названием, портрет гостя.
const SOLID: [IRect; 3] = [
    IRect::new(0, 636, 793, 132),
    IRect::new(248, 585, 290, 60),
    IRect::new(478, 611, 62, 40),
];
const BUY: IRect = IRect::new(538, 223, 248, 414);
const BUY_GARRISON: IRect = IRect::new(0, 223, 248, 414);
const SIEGE: IRect = IRect::new(537, 460, 250, 176);
const IMPORT: IRect = IRect::new(465, 672, 143, 96);

/// Место отряда на панели.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    Garrison(usize),
    Army(usize),
    Engine(usize),
}

/// Диалог панели.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dialog {
    Army,
    Garrison,
    Siege,
    Import,
}

impl Dialog {
    fn rect(self) -> IRect {
        match self {
            Dialog::Army => BUY,
            Dialog::Garrison => BUY_GARRISON,
            Dialog::Siege => SIEGE,
            Dialog::Import => IMPORT,
        }
    }
}

#[derive(Resource, Default, Debug)]
pub struct CastleUi {
    sel: Vec<Place>,
    pub dialog: Option<Dialog>,
    /// Развёрнуты умения полководца.
    skills: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Page(Page),
    Squad(Place),
    Buy(Dialog),
    /// Перевести выбранные отряды: из армии в гарнизон или обратно.
    Move(bool),
    /// Пополнить: гарнизон (`true`) или армию; только выбранные (`true`) или все.
    Fill(bool, bool),
    Delete(bool),
    Food,
    Skills,
    Learn(Skill),
    Visitor,
    Governor,
    Close,
    Recruit(UnitId),
    Order(GoodId),
}

#[derive(Resource, Default)]
struct Hits {
    panel: Vec<Hit<Act>>,
    dialog: Vec<Hit<Act>>,
}

#[derive(Component)]
struct PanelRoot;

#[derive(Component)]
struct DialogRoot;

/// Ввод панели города.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CastleInput;

pub struct CastlePlugin;

impl Plugin for CastlePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CastleUi>()
            .init_resource::<Hits>()
            .add_systems(Startup, spawn)
            .add_systems(
                Update,
                (
                    input
                        .in_set(CastleInput)
                        .after(super::ui::ui_clicks)
                        .before(super::map::map_input),
                    follow
                        .after(super::map::map_input)
                        .before(super::ui::refresh_windows)
                        .before(OrigDraw),
                    draw.in_set(OrigDraw),
                ),
            );
    }
}

fn spawn(mut commands: Commands) {
    let z = Z_WINDOW + 2.0 * WinKind::ALL.len() as f32;
    let root = spawn_panel(&mut commands, WinKind::Castle, PANEL, z, PanelRoot);
    // мышь занимают только непрозрачные части
    commands.entity(root).insert(UiWindow {
        kind: WinKind::Castle,
        rect: SOLID[0],
        close: None,
    });
    for rect in &SOLID[1..] {
        commands.spawn(UiWindow {
            kind: WinKind::Castle,
            rect: *rect,
            close: None,
        });
    }
    spawn_panel(&mut commands, WinKind::Recruit, BUY, z + 2.0, DialogRoot);
}

/// Своя провинция, город которой показывает панель.
fn shown(session: &Session, w: &SimWorld) -> Option<(usize, ProvinceId)> {
    let id = session.selected?;
    let k = w.province(id)?.owner?;
    (Some(k) == w.player).then_some((k, id))
}

/// Панель, колонка города и диалог живут вместе; гость города — выбранная армия.
#[allow(clippy::too_many_arguments)]
fn follow(
    session: Option<ResMut<Session>>,
    world: Option<Res<SimWorldRes>>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<CastleUi>,
    mut town: ResMut<TownUi>,
    mut selected: ResMut<SelectedArmy>,
    mut last: Local<Option<ProvinceId>>,
    mut visitor: Local<Option<ArmyId>>,
) {
    let (Some(mut session), Some(world)) = (session, world) else {
        return;
    };
    // выбранная на карте армия вошла в город — показать город
    if open.is_open(WinKind::Army)
        && let Some(a) = selected.0.and_then(|id| world.armies.get(id))
        && a.in_town
        && a.owner.is_some()
        && a.owner == world.player
    {
        session.selected = Some(a.province);
        open.open(WinKind::Castle);
    }
    let at = shown(&session, &world).filter(|_| open.is_open(WinKind::Castle));
    let Some((_, id)) = at else {
        for k in [WinKind::Castle, WinKind::Town, WinKind::Recruit] {
            open.close(k);
        }
        if last.take().is_some() {
            *ui = CastleUi::default();
            *visitor = None;
        }
        return;
    };
    if *last != Some(id) {
        *last = Some(id);
        *ui = CastleUi::default();
        *visitor = None;
    }
    let guest = world.town_visitor(id);
    if guest != *visitor {
        // маршал вышел по приказу — панель переходит к нему
        if guest.is_none()
            && let Some(a) = visitor.and_then(|v| world.armies.get(v))
            && selected.0 == Some(a.id)
        {
            *visitor = None;
            open.close(WinKind::Town);
            open.close(WinKind::Recruit);
            open.open(WinKind::Army);
            return;
        }
        *visitor = guest;
        ui.sel.clear();
    }
    if selected.0 != guest {
        selected.0 = guest;
    }
    if guest.is_none() && matches!(ui.dialog, Some(Dialog::Army | Dialog::Siege)) {
        ui.dialog = None;
    }
    // диалог гарнизона и колонка города — на одном месте
    if ui.dialog == Some(Dialog::Garrison) && open.is_open(WinKind::Town) {
        open.close(WinKind::Town);
        town.popup = None;
    }
    if ui.dialog.is_some() != open.is_open(WinKind::Recruit) {
        if ui.dialog.is_some() {
            open.open(WinKind::Recruit);
        } else {
            open.close(WinKind::Recruit);
        }
    }
}

fn squad_ref(place: Place, id: ProvinceId, guest: Option<ArmyId>) -> Option<SquadRef> {
    Some(match place {
        Place::Garrison(i) => SquadRef::Garrison(id, i),
        Place::Army(i) => SquadRef::Army(guest?, i),
        Place::Engine(i) => SquadRef::Engine(guest?, i),
    })
}

fn in_garrison(p: Place) -> bool {
    matches!(p, Place::Garrison(_))
}

/// Занятые места гарнизона (`true`) или армии гостя.
fn places(w: &SimWorld, id: ProvinceId, guest: Option<ArmyId>, garrison: bool) -> Vec<Place> {
    if garrison {
        let n = w.armies.garrison(id).map_or(0, |g| g.squads.len());
        (0..n).map(Place::Garrison).collect()
    } else {
        guest
            .and_then(|g| w.armies.get(g))
            .map(|a| {
                (0..a.squads.len())
                    .map(Place::Army)
                    .chain((0..a.engines.len()).map(Place::Engine))
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn is_full(w: &SimWorld, t: &SimTables, r: SquadRef) -> bool {
    w.squad_ref(r)
        .is_none_or(|s| s.men >= t.army.def(s.unit).size)
}

#[allow(clippy::too_many_arguments)]
fn input(
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    pointer: Res<UiPointer>,
    hits: Res<Hits>,
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    session: Option<Res<Session>>,
    world: Option<ResMut<SimWorldRes>>,
    (mut open, mut ui, mut town, mut court): (
        ResMut<OpenWindows>,
        ResMut<CastleUi>,
        ResMut<TownUi>,
        ResMut<super::noble_menu::NobleMenu>,
    ),
    mut toasts: ResMut<Toasts>,
) {
    if !buttons.just_pressed(MouseButton::Left) || !open.is_open(WinKind::Castle) {
        return;
    }
    let (Some(t), Some(kt), Some(session), Some(mut world), Some(v)) =
        (tables, kt, session, world, pointer.at(Board::BottomLeft))
    else {
        return;
    };
    let Some((k, id)) = shown(&session, &world) else {
        return;
    };
    let hit = ui
        .dialog
        .and_then(|_| hit_at(&hits.dialog, v))
        .or_else(|| hit_at(&hits.panel, v));
    let Some(act) = hit.and_then(|h| h.act) else {
        // щелчок по карте закрывает диалог
        if ui.dialog.is_some_and(|d| !d.rect().contains(v.x, v.y)) && !pointer.over_ui {
            ui.dialog = None;
            buttons.clear_just_pressed(MouseButton::Left);
        }
        return;
    };
    buttons.clear_just_pressed(MouseButton::Left);
    let guest = world.town_visitor(id);
    let mut fail = |r: Result<(), String>| {
        if let Err(e) = r {
            toasts.push(e, false);
        }
    };
    let chosen = |ui: &CastleUi, garrison: bool| -> Vec<Place> {
        let mut v: Vec<Place> = ui
            .sel
            .iter()
            .copied()
            .filter(|p| in_garrison(*p) == garrison)
            .collect();
        // с конца: номера оставшихся не сдвигаются
        v.sort_by_key(|p| {
            let (Place::Garrison(i) | Place::Army(i) | Place::Engine(i)) = *p;
            std::cmp::Reverse(i)
        });
        v
    };
    match act {
        Act::Page(p) => {
            town.popup = None;
            if open.is_open(WinKind::Town) && town.page == p {
                open.close(WinKind::Town);
            } else {
                if ui.dialog == Some(Dialog::Garrison) {
                    ui.dialog = None;
                }
                town.page = p;
                open.open(WinKind::Town);
            }
        }
        Act::Squad(p) => {
            let many = keys.any_pressed([
                KeyCode::ShiftLeft,
                KeyCode::ShiftRight,
                KeyCode::ControlLeft,
                KeyCode::ControlRight,
            ]);
            if ui.sel.contains(&p) {
                ui.sel.retain(|x| *x != p);
            } else {
                if !many {
                    ui.sel.retain(|x| in_garrison(*x) != in_garrison(p));
                }
                ui.sel.push(p);
            }
        }
        Act::Buy(d) => ui.dialog = if ui.dialog == Some(d) { None } else { Some(d) },
        Act::Close => ui.dialog = None,
        Act::Move(to_garrison) => {
            let Some(g) = guest else { return };
            for p in chosen(&ui, !to_garrison) {
                let r = match p {
                    Place::Army(i) => world.to_garrison(g, i),
                    Place::Garrison(i) => world.from_garrison(g, i),
                    // машины остаются с маршалом
                    Place::Engine(_) => continue,
                };
                if let Err(e) = r {
                    fail(Err(err_text(&e)));
                    break;
                }
            }
            ui.sel.clear();
        }
        Act::Fill(garrison, selected) => {
            let list = if selected {
                chosen(&ui, garrison)
            } else {
                places(&world, id, guest, garrison)
            };
            for r in list.into_iter().filter_map(|p| squad_ref(p, id, guest)) {
                if is_full(&world, &t, r) {
                    continue;
                }
                if let Err(e) = world.refill(&t, k, id, r) {
                    fail(Err(err_text(&e)));
                    break;
                }
            }
        }
        Act::Delete(garrison) => {
            for r in chosen(&ui, garrison)
                .into_iter()
                .filter_map(|p| squad_ref(p, id, guest))
            {
                fail(world.disband_squad(r).map_err(|e| err_text(&e)));
            }
            ui.sel.clear();
        }
        Act::Food => {
            if let Some(g) = guest {
                // полный обоз — не ошибка
                let _ = world.refill_food(&t, g);
            }
        }
        Act::Skills => ui.skills = !ui.skills,
        Act::Learn(s) => {
            if let Some(m) = guest.and_then(|g| world.armies.get(g)).and_then(|a| a.marshal) {
                let _ = world.learn_skill(&kt, k, m, s);
            }
        }
        Act::Visitor => {
            if let Some(m) = guest.and_then(|g| world.armies.get(g)).and_then(|a| a.marshal) {
                court.toggle(m, IVec2::new(465, 570));
            }
        }
        Act::Governor => {
            if let Some(g) = world.province(id).and_then(|p| p.governor) {
                court.toggle(g, IVec2::new(0, 563));
            }
        }
        Act::Recruit(u) => {
            let into = match (ui.dialog, guest) {
                (Some(Dialog::Garrison), _) => RecruitInto::Garrison,
                (_, Some(g)) => RecruitInto::Army(g),
                _ => return,
            };
            fail(world.recruit(&t, k, id, u, into).map_err(|e| err_text(&e)));
        }
        Act::Order(g) => {
            let r = world.order_exotic(&t, k, g, id);
            if r.is_ok() {
                ui.dialog = None;
            }
            fail(
                r.map(|_| ())
                    .map_err(|e| super::town::model::action_error_ru(&e)),
            );
        }
    }
}

/// Причина, по которой отряд не нанять.
pub fn block_line(t: &SimTables, b: RecruitBlock) -> String {
    match b {
        RecruitBlock::NeedBuilding(id) => format!("Требуется постройка: {}.", t.buildings[id].name),
        RecruitBlock::NeedGood(g) => {
            format!("Требуется ходовой товар: {}.", t.goods[g as usize].name)
        }
        RecruitBlock::NeedFaith(f) => {
            use crate::sim::tables::Faith::*;
            match f {
                Catholic => "Требуется католическая вера.",
                Orthodox => "Требуется православная вера.",
                Muslim => "Требуется мусульманская вера.",
                Pagan => "Требуется языческая вера.",
            }
            .into()
        }
        RecruitBlock::CultureOnly => "Доступно только Орде.".into(),
        RecruitBlock::NeedEngineering(l) => {
            format!("Требуется умение полководца: Инженер, уровень {l}.")
        }
        RecruitBlock::EngineNeedsArmy => "Требуется полководец.".into(),
        RecruitBlock::NoGold => "Недостаточно золота.".into(),
        RecruitBlock::NoFood => "Недостаточно продовольствия.".into(),
        RecruitBlock::NoPeople => "Недостаточно людей.".into(),
        RecruitBlock::Full => "Нет свободных ячеек.".into(),
    }
}

/// Всё, что нужно панели.
struct Cx<'a> {
    w: &'a SimWorld,
    t: &'a SimTables,
    kt: &'a KnightTablesRes,
    texts: &'a OrigTexts,
    names: Names<'a>,
    towns: Option<&'a TownTexts>,
    adv: Option<&'a super::advantages::AdvData>,
    k: usize,
    id: ProvinceId,
    guest: Option<ArmyId>,
}

impl Cx<'_> {
    fn tip(&self, key: &str) -> Tip {
        self.names.tip(
            self.texts,
            &format!("worldviewbottom_{key}"),
            Some(self.k),
            Some(self.id),
        )
    }

    fn text(&self, key: &str) -> String {
        super::orig::expand(&self.texts.one(&format!("castle_world_view;{key}")), 0, |n, c| {
            self.names.tag(Some(self.k), Some(self.id), n, c)
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    (art, fonts, texts, towns, adv): (
        Res<OrigArt>,
        Option<Res<Fonts>>,
        Res<OrigTexts>,
        Option<Res<TownTexts>>,
        Option<Res<super::advantages::AdvData>>,
    ),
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
    mut ui: ResMut<CastleUi>,
    town: Res<TownUi>,
    mut hits: ResMut<Hits>,
    mut tip: ResMut<TipOut>,
    panel: Single<(Entity, &mut Surface), (With<PanelRoot>, Without<DialogRoot>)>,
    dialog: Single<
        (Entity, &mut Surface, &mut UiWindow, &mut Transform),
        (With<DialogRoot>, Without<PanelRoot>),
    >,
) {
    if !open.is_open(WinKind::Castle) {
        if !hits.panel.is_empty() {
            *hits = Hits::default();
        }
        return;
    }
    let (Some(fonts), Some(data), Some(session), Some(t), Some(kt), Some(world)) =
        (fonts, data, session, tables, kt, world)
    else {
        return;
    };
    let Some((k, id)) = shown(&session, &world) else {
        return;
    };
    let guest = world.town_visitor(id);
    // отряды могли уйти: выбор — только по занятым местам
    let alive: Vec<Place> = [true, false]
        .into_iter()
        .flat_map(|g| places(&world, id, guest, g))
        .collect();
    if ui.sel.iter().any(|p| !alive.contains(p)) {
        ui.sel.retain(|p| alive.contains(p));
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
        towns: towns.as_deref(),
        adv: adv.as_deref(),
        k,
        id,
        guest,
    };
    let down = buttons.pressed(MouseButton::Left);
    let on_dialog = pointer
        .at(Board::BottomLeft)
        .is_some_and(|v| ui.dialog.is_some_and(|d| d.rect().contains(v.x, v.y)));

    let (root, mut surface) = panel.into_inner();
    let cursor = pointer.at(Board::BottomLeft).filter(|_| !on_dialog);
    let mut c = Canvas::new(&art, &fonts, (PANEL.x, PANEL.y), cursor, down);
    draw_panel(&mut c, &cx, &ui, open.is_open(WinKind::Town).then_some(town.page));
    if let Some(x) = c.tip.take() {
        tip.0 = Some(x);
    }
    hits.panel = c.finish(&mut commands, root, &mut surface);

    let (root, mut surface, mut win, mut tf) = dialog.into_inner();
    let Some(d) = ui.dialog else {
        hits.dialog.clear();
        return;
    };
    let r = d.rect();
    if win.rect != r {
        win.rect = r;
        let p = virtual_to_world(Vec2::new(r.x as f32, r.y as f32));
        tf.translation = p.extend(tf.translation.z);
    }
    let mut c = Canvas::new(&art, &fonts, (r.x, r.y), pointer.at(Board::BottomLeft), down);
    match d {
        Dialog::Army | Dialog::Garrison => draw_buy(&mut c, &cx, d),
        Dialog::Siege => draw_siege(&mut c, &cx),
        Dialog::Import => draw_import(&mut c, &cx),
    }
    if let Some(x) = c.tip.take() {
        tip.0 = Some(x);
    }
    hits.dialog = c.finish(&mut commands, root, &mut surface);
}

/// Рамка кнопок-картинок 66 × 41 (`btn_frame`, кадры N, R, S).
fn picture_button(c: &mut Canvas<Act>, r: IRect, on: bool, act: Act, tip: Tip) {
    let f = c.frame_of(r, 3, on, true);
    c.part("castle/btn_frame", IRect::new(f * r.w, 0, r.w, r.h), r.x, r.y);
    c.hit(r, Some(act), || tip);
}

fn draw_panel(c: &mut Canvas<Act>, cx: &Cx, ui: &CastleUi, page: Option<Page>) {
    let (w, t, k, id) = (cx.w, cx.t, cx.k, cx.id);
    let Some(p) = w.province(id) else { return };
    c.part("castle/back", IRect::new(0, 0, 793, 202), 0, 0);
    for (x, fx) in [(11, 2), (726, 717)] {
        c.shield(cx.names.data, w.period, k, true, fx, 100);
        c.hit(IRect::new(x, 105, 58, 74), None, || cx.tip("ri_shield"));
    }

    // стройка и настроения
    let r = IRect::new(87, 74, 66, 41);
    match &p.town.construction {
        Some(b) => {
            c.building(b.building, 0, r.x, r.y);
            let cost = t.buildings[b.building].cost_workers.max(1);
            let w = (59 * b.progress / cost).clamp(0, 59) as i32;
            c.fill(IRect::new(r.x + 3, r.y + 36, w, 2), rgb(0, 255, 0));
        }
        None => c.image("castle/building", r.x, r.y),
    }
    let key = if p.town.construction.is_some() {
        "build_full"
    } else {
        "build_empty"
    };
    picture_button(
        c,
        r,
        page == Some(Page::Buildings),
        Act::Page(Page::Buildings),
        cx.tip(key),
    );
    let r = IRect::new(168, 74, 66, 41);
    c.image("castle/rr", r.x, r.y);
    let (color, shadow) = match p.risk {
        ..=0 => (rgb(0, 255, 0), BLACK),
        1..=25 => (rgb(240, 135, 19), rgb(255, 0, 0)),
        _ => (rgb(255, 0, 0), rgb(240, 135, 19)),
    };
    c.text(
        format!("{}%", p.risk),
        "mon_cor_18b",
        color,
        Some(shadow),
        r.x,
        r.y + 12,
        Align::Center,
        Some(r.w),
    );
    picture_button(
        c,
        r,
        page == Some(Page::Mood),
        Act::Page(Page::Mood),
        cx.tip("rr"),
    );

    draw_garrison(c, cx, ui);
    draw_visitor(c, cx, ui);

    // наместник
    let r = IRect::new(246, 47, 58, 69);
    if let Some(kn) = p.governor.and_then(|g| w.kingdoms[k].court.get(g)) {
        c.knight(cx.kt, kn, r.x, r.y);
        c.hit(r, Some(Act::Governor), || {
            Tip::new(
                format!(
                    "{}, {}",
                    cx.kt.full_name(kn),
                    upper_first(&cx.kt.work_title(kn, "base"))
                ),
                "",
            )
        });
    } else {
        c.hit(r, None, || cx.tip("ri_emptygovernor"));
    }

    // лента: город и провинция
    let info = cx.names.data.world.province(id);
    let realm = cx.names.realm(id, "base");
    let town = info
        .and_then(|x| x.town.as_deref())
        .and_then(|n| cx.towns?.town_ru(n))
        .map_or_else(|| realm.clone(), str::to_owned);
    let r = IRect::new(296, 34, 190, 26);
    c.label(town, "old_eng_14", BLACK, Some(rgb(212, 212, 212)), r);
    c.hit(r, None, || cx.tip("ri_realm"));
    let r = IRect::new(296, 59, 190, 20);
    c.label(format!("({realm})"), "msg_ktitle", WHITE, Some(BLACK), r);
    c.hit(r, None, || cx.tip("ri_province"));

    // жители, выход провинции, склад
    let people = p.town.population().max(0) as i32;
    c.meter("castle_c/new_pop", 10, people, 331, 88, 124);
    let faith = p.faith;
    c.part(
        "ui/foreign/faiths_title",
        IRect::new(faith as i32 * 27, 0, 27, 27),
        324,
        110,
    );
    let y = p.output.yield_;
    let pale = Some(rgb(200, 200, 200));
    for (v, x, y, w, dx, font, key) in [
        (y.piety, 329, 110, 40, 18, "dipl_title", "ri_faith"),
        (y.gold, 376, 110, 46, 26, "dipl_title", "ri_gold"),
        (y.books, 426, 110, 40, 25, "dipl_title", "ri_books"),
        (y.food, 319, 145, 45, 24, "dipl_title", "ri_food"),
        (y.workers, 373, 145, 44, 29, "dipl_pers", "ri_surfs"),
    ] {
        let r = IRect::new(x, y, w, 24);
        let s = if v == 0 { "-".into() } else { v.to_string() };
        c.left(s, font, BLACK, pale, r, dx);
        c.hit(r, None, || cx.tip(key));
    }
    let cap = p.output.food_storage.max(1);
    let r = IRect::new(329, 171, 127, 31);
    c.left(
        format!("{}/{}", p.town.food, p.output.food_storage),
        "castle_small",
        WHITE,
        None,
        IRect::new(329, 171, 50, 12),
        0,
    );
    let ears = (p.town.food * 18 / cap).clamp(0, 18) as i32;
    c.meter("castle_c/new_food", 7, ears, 329, 183, 126);
    c.hit(r, None, || cx.tip("food_storage"));
    // вера жителей
    let r = IRect::new(262, 143, 46, 46);
    c.part(parts::faith_medal(faith), IRect::new(0, 0, 46, 46), r.x, r.y);
    c.hit(r, None, || cx.tip("ri_religion"));

    // ввоз редкостей: якорь появляется с адмиралтейством, в приморском городе место его видно
    let r = IRect::new(417, 134, 40, 40);
    if let Some(i) = w.import_at(k, id) {
        c.image("castle/exotic_back", r.x, r.y);
        let name = format!("exotics/{}", slug(&t.goods[i.good as usize].id));
        c.part(&name, IRect::new(0, 0, 32, 32), r.x + 4, r.y + 4);
        let (done, total) = w.import_progress(t, i);
        if !i.active() {
            let full = (28 * done / total.max(1)) as i32;
            c.fill(IRect::new(r.x + 6, r.y + 34, full, 2), rgb(0, 255, 0));
        }
        let name = t.goods[i.good as usize].name.clone();
        c.hit(r, None, || Tip::new(name, ""));
    } else if w.has_admiralty(t, id) {
        c.button(
            "castle/anchor",
            r,
            4,
            ui.dialog == Some(Dialog::Import),
            true,
            Act::Buy(Dialog::Import),
            || cx.tip("importing_empty"),
        );
    } else if info.is_some_and(crate::sim::features::is_coastal) {
        c.part("castle/anchor", IRect::new(120, 0, 40, 40), r.x, r.y);
        c.hit(r, None, || cx.tip("importing_empty"));
    }
}

/// Кнопка управления отрядами 23 × 23.
fn control(c: &mut Canvas<Act>, cx: &Cx, name: &str, at: (i32, i32), on: bool, act: Act, key: &str) {
    c.button(
        &format!("castle/{name}"),
        IRect::new(at.0, at.1, 23, 23),
        4,
        false,
        on,
        act,
        || cx.tip(key),
    );
}

/// Одно место палитры отрядов.
fn squad_slot(
    c: &mut Canvas<Act>,
    cx: &Cx,
    ui: &CastleUi,
    place: Place,
    at: (i32, i32),
    empty: (Dialog, &str),
) {
    let r = IRect::new(at.0, at.1, SQUAD, SQUAD);
    let s = squad_ref(place, cx.id, cx.guest).and_then(|r| cx.w.squad_ref(r));
    match s {
        Some(s) => {
            let on = ui.sel.contains(&place);
            c.squad(cx.t, s, r.x, r.y, on);
            if !on && c.hover(r) {
                c.image_ex(
                    "castle/buy_army/armyslot",
                    None,
                    r.x,
                    r.y,
                    None,
                    Color::srgba(1.0, 1.0, 1.0, 0.6),
                );
            }
            c.hit(r, Some(Act::Squad(place)), || {
                parts::squad_tip(cx.texts, cx.t, s)
            });
        }
        None => {
            if c.hover(r) {
                c.image_ex(
                    "castle/buy_army/armyslot",
                    None,
                    r.x,
                    r.y,
                    None,
                    Color::srgba(1.0, 1.0, 1.0, 0.6),
                );
            }
            c.hit(r, Some(Act::Buy(empty.0)), || cx.texts.tip(empty.1));
        }
    }
}

fn draw_garrison(c: &mut Canvas<Act>, cx: &Cx, ui: &CastleUi) {
    for i in 0..GARRISON_SLOTS {
        let at = (81 + (i as i32 % 3) * 36, 128 + (i as i32 / 3) * 37);
        squad_slot(
            c,
            cx,
            ui,
            Place::Garrison(i),
            at,
            (Dialog::Garrison, "empty_garrison_squad_slot"),
        );
    }
    let any = ui.sel.iter().any(|p| in_garrison(*p));
    let worn = places(cx.w, cx.id, cx.guest, true)
        .into_iter()
        .filter_map(|p| squad_ref(p, cx.id, cx.guest))
        .any(|r| !is_full(cx.w, cx.t, r));
    let (x, y) = (190, 129);
    let move_on = any && cx.guest.is_some();
    control(c, cx, "ab_toarmy", (x + 33, y + 22), move_on, Act::Move(false), "garrison_moveto");
    control(c, cx, "ab_fillall", (x + 17, y + 44), worn, Act::Fill(true, false), "garrison_refillall");
    control(c, cx, "ab_fillsquad", (x + 17, y + 1), any, Act::Fill(true, true), "garrison_refillselection");
    control(c, cx, "ab_delete", (x, y + 22), any, Act::Delete(true), "garrison_delete");
}

fn draw_visitor(c: &mut Canvas<Act>, cx: &Cx, ui: &CastleUi) {
    let (w, k) = (cx.w, cx.k);
    let army = cx.guest.and_then(|g| w.armies.get(g));
    let key = if army.is_some() {
        "buyarmy"
    } else {
        "buyarmydisabled"
    };
    let buying = matches!(ui.dialog, Some(Dialog::Army));
    c.button(
        "castle/buy_army",
        IRect::new(552, 75, 40, 40),
        4,
        buying,
        army.is_some(),
        Act::Buy(Dialog::Army),
        || cx.tip(key),
    );
    let place = IRect::new(479, 47, 58, 69);
    let Some(a) = army else {
        c.hit(place, None, || cx.tip("ri_emptyvisitor"));
        let r = IRect::new(612, 96, 96, 106);
        c.text(
            cx.text("no marshal"),
            "dipl_title",
            WHITE,
            Some(BLACK),
            r.x,
            r.y,
            Align::Left,
            Some(r.w),
        );
        return;
    };
    // отряды и машины
    c.image("castle/slots_army", 607, 97);
    c.image("castle/slots_siege", 536, 134);
    for i in 0..ARMY_SQUADS {
        let at = (609 + (i as i32 % 3) * 34, 100 + (i as i32 / 3) * 34);
        squad_slot(
            c,
            cx,
            ui,
            Place::Army(i),
            at,
            (Dialog::Army, "empty_visitor_squad_slot"),
        );
    }
    for i in 0..ARMY_ENGINES {
        let at = (538 + (i as i32 % 2) * 35, 135 + (i as i32 / 2) * 34);
        squad_slot(
            c,
            cx,
            ui,
            Place::Engine(i),
            at,
            (Dialog::Siege, "empty_siege_squad_slot"),
        );
    }
    let any = ui.sel.iter().any(|p| !in_garrison(*p));
    let movable = ui.sel.iter().any(|p| matches!(p, Place::Army(_)));
    let worn = places(w, cx.id, cx.guest, false)
        .into_iter()
        .filter_map(|p| squad_ref(p, cx.id, cx.guest))
        .any(|r| !is_full(w, cx.t, r));
    let (x, y) = (602, 67);
    control(c, cx, "ab_togar", (x + 3, y), movable, Act::Move(true), "visitor_moveto");
    control(c, cx, "ab_fillsquad", (x + 30, y), any, Act::Fill(false, true), "visitor_refillselection");
    control(c, cx, "ab_fillall", (x + 57, y), worn, Act::Fill(false, false), "visitor_refillall");
    control(c, cx, "ab_delete", (x + 84, y), any, Act::Delete(false), "visitor_delete");
    // обоз
    let r = IRect::new(483, 142, 44, 60);
    c.image("castle/food_cart", 483, 142);
    c.label(
        format!("{}/{}", a.food(), cx.t.army.c.max_food),
        "rebels",
        WHITE,
        None,
        IRect::new(478, 189, 50, 12),
    );
    c.hit(r, Some(Act::Food), || cx.tip("food_army"));
    // маршал
    let Some((m, kn)) = a.marshal.and_then(|m| Some((m, w.kingdoms[k].court.get(m)?))) else {
        return;
    };
    c.knight(cx.kt, kn, place.x, place.y);
    c.hit(place, Some(Act::Visitor), || {
        Tip::new(
            format!(
                "{}, {}",
                cx.kt.full_name(kn),
                upper_first(&cx.kt.work_title(kn, "base"))
            ),
            "",
        )
    });
    let r = IRect::new(538, 47, 15, 44);
    let f = c.frame_of(r, 3, false, true);
    c.part(
        "castle/skills_button",
        IRect::new(f * 15, i32::from(ui.skills) * 44, 15, 44),
        r.x,
        r.y,
    );
    c.hit(r, Some(Act::Skills), || cx.tip("visitor_skillexpand"));
    // звезда опыта: светится, когда есть нераспределённое очко
    let points = w.skill_points(cx.kt, k, m);
    if points > 0 {
        c.part("castle_a/goldstar", IRect::new(0, 0, 25, 24), 474, 99);
    } else {
        c.part("castle/goldstardisabled", IRect::new(0, 0, 25, 24), 474, 99);
    }
    c.left(
        points.to_string(),
        "window",
        WHITE,
        Some(BLACK),
        IRect::new(491, 106, 18, 18),
        2,
    );
    let key = if points > 0 {
        "visitor_levelup"
    } else {
        "visitor_levelup_disabled"
    };
    c.hit(IRect::new(474, 99, 32, 25), Some(Act::Skills), || cx.tip(key));
    let level = cx.kt.level_for_xp(kn.xp);
    let (lo, hi) = (cx.kt.xp_for_level(level), cx.kt.xp_for_level(level + 1));
    let part = (26 * (kn.xp.saturating_sub(lo)) / (hi.saturating_sub(lo)).max(1)).min(26) as i32;
    c.image("castle/progress_empty", 508, 111);
    if part > 0 {
        c.part("castle/progress_full", IRect::new(0, 0, part, 5), 510, 113);
    }
    c.hit(IRect::new(508, 110, 30, 10), None, || {
        cx.tip("visitor_levelprogress")
    });
    // умения
    if ui.skills {
        let (x, y) = (545, 47);
        c.image("castle/skills_back", x, y);
        c.hit(IRect::new(x, y, 123, 68), None, Tip::default);
        let offers = w.skill_choices(cx.kt, k, m);
        for i in 0..MAX_SKILLS {
            let at = (x + [7, 45, 83][i % 3], y + (i as i32 / 3) * 32);
            let r = IRect::new(at.0, at.1, 39, 33);
            let own = kn.skills.get(i).copied();
            c.skill(own, at.0, at.1, own.is_some_and(|(s, _)| offers.contains(&s)));
            if let Some((s, l)) = own {
                let act = offers.contains(&s).then_some(Act::Learn(s));
                c.hit(r, act, || parts::skill_tip(cx.kt, s, l));
            }
        }
        // новое очко: новые умения на выбор — рядом с панелью
        let new: Vec<Skill> = offers
            .into_iter()
            .filter(|s| kn.skill_level(*s) == 0)
            .collect();
        for (i, s) in new.into_iter().enumerate() {
            let at = (x + 7 + i as i32 * 38, y - 34);
            c.skill(Some((s, 1)), at.0, at.1, true);
            c.hit(IRect::new(at.0, at.1, 39, 33), Some(Act::Learn(s)), || {
                parts::skill_tip(cx.kt, s, 0)
            });
        }
    }
}

/// Подсказка отряда в найме: «Крестьяне (1 чел, 50 золота, 20 еды)», описание, чего не хватает.
fn unit_tip(cx: &Cx, o: &RecruitOption) -> Tip {
    let d = cx.t.army.def(o.unit);
    let mut tip = cx.texts.tip(&d.id.to_lowercase()).fill(|_, _| None);
    tip.title = format!("{} (1 чел, {} золота, {} еды)", d.name, o.gold, o.food);
    for &b in &o.blocks {
        tip = tip.line(block_line(cx.t, b), true);
    }
    tip
}

/// Палитра отрядов 41 × 41, четыре в ряд.
fn units(c: &mut Canvas<Act>, cx: &Cx, list: &[&RecruitOption], x: i32, y: i32, dy: i32) {
    for (i, o) in list.iter().take(8).enumerate() {
        let r = IRect::new(
            x + (i as i32 % 4) * 46,
            y + (i as i32 / 4) * (41 + dy),
            41,
            41,
        );
        // кадры: цветной, тёмный (сейчас нельзя), серый рельеф (нет условий)
        let f = if o.blocks.iter().any(|b| b.is_hard()) {
            2
        } else {
            i32::from(!o.ok())
        };
        let d = cx.t.army.def(o.unit);
        let name = format!("unit_m/{}", slug(&d.id));
        c.part(&name, IRect::new(0, f * 41, 41, 41), r.x, r.y);
        let over = i32::from(o.ok() && c.hover(r));
        c.part("castle/buy_army/frame_big", IRect::new(0, over * 41, 41, 41), r.x, r.y);
        let act = o.ok().then_some(Act::Recruit(o.unit));
        c.hit(r, act, || unit_tip(cx, o));
    }
}

fn close_button(c: &mut Canvas<Act>, x: i32, y: i32) {
    let r = IRect::new(x, y, 26, 25);
    c.button("castle/buy_army/close", r, 3, false, true, Act::Close, Tip::default);
}

fn dialog_title(c: &mut Canvas<Act>, s: String, w: i32) {
    c.label(
        s,
        "happy_1",
        BLACK,
        Some(rgb(180, 180, 180)),
        IRect::new(0, 7, w, 30),
    );
}

fn draw_buy(c: &mut Canvas<Act>, cx: &Cx, d: Dialog) {
    c.image("castle/buy_army/back", 0, 0);
    dialog_title(c, cx.text("buy_army_caption"), 248);
    let into = match cx.guest {
        Some(g) if d == Dialog::Army => RecruitInto::Army(g),
        _ => RecruitInto::Garrison,
    };
    let all = cx.w.recruit_options(cx.t, cx.k, cx.id, into);
    for (tab, key, y) in [
        (RecruitTab::Kingdom, "buy_army_special_kingdom", 46),
        (RecruitTab::Local, "buy_army_local_realm", 169),
        (RecruitTab::LocalSpecial, "buy_army_special_realm", 291),
    ] {
        c.left(
            cx.text(key),
            "rebels",
            WHITE,
            Some(BLACK),
            IRect::new(0, y, 248, 20),
            20,
        );
        let list: Vec<&RecruitOption> = all
            .iter()
            .filter(|o| o.tab == tab && !cx.t.army.def(o.unit).siege)
            .collect();
        units(c, cx, &list, 33, y + 22, 5);
    }
    c.image("castle/buy_army/separator", 17, 158);
    c.image("castle/buy_army/separator", 17, 279);
    close_button(c, 210, 385);
}

fn draw_siege(c: &mut Canvas<Act>, cx: &Cx) {
    c.image("castle/buy_army/siege_back", 0, 0);
    dialog_title(c, cx.text("buy_siege_caption"), 250);
    c.left(
        cx.text("buy_siege_kingdom"),
        "rebels",
        WHITE,
        Some(BLACK),
        IRect::new(0, 46, 250, 20),
        20,
    );
    let Some(g) = cx.guest else { return };
    let all = cx
        .w
        .recruit_options(cx.t, cx.k, cx.id, RecruitInto::Army(g));
    let list: Vec<&RecruitOption> = all
        .iter()
        .filter(|o| cx.t.army.def(o.unit).siege)
        .collect();
    units(c, cx, &list, 33, 66, 2);
    close_button(c, 211, 147);
}

fn draw_import(c: &mut Canvas<Act>, cx: &Cx) {
    c.image("castle/exoticsimport/exotics_table", 0, 0);
    c.label(
        cx.texts.one("exoticswnd;caption"),
        "dipl_pers",
        BLACK,
        Some(rgb(180, 180, 180)),
        IRect::new(0, 0, 143, 27),
    );
    let kd = &cx.w.kingdoms[cx.k];
    let list = cx.t.goods.iter().enumerate().filter(|(_, g)| g.exotic);
    for (i, (gi, g)) in list.enumerate() {
        let r = IRect::new(4 + (i as i32 % 4) * 33, 23 + (i as i32 / 4) * 33, 32, 32);
        let cost =
            g.cost_gold * (100 - cx.t.king_economy.import_discount(kd.king_economy)) / 100;
        let have = kd.imports.iter().any(|x| x.good as usize == gi);
        let ok = !have && kd.treasury.gold >= cost;
        c.part(
            &format!("exotics/{}", slug(&g.id)),
            IRect::new(0, i32::from(!ok) * 32, 32, 32),
            r.x,
            r.y,
        );
        let f = c.frame_of(r, 3, false, true);
        c.part("castle/exoticsimport/exotics_rollover", IRect::new(f * 32, 0, 32, 32), r.x, r.y);
        c.hit(r, ok.then_some(Act::Order(gi as GoodId)), || {
            let t = Tip::new(
                format!("{} ({cost} золота)", g.name),
                cx.adv.map_or_else(String::new, |a| super::orig::plain(&a.texts.good_desc(gi as GoodId))),
            );
            if !have && !ok {
                t.line(block_line(cx.t, RecruitBlock::NoGold), true)
            } else {
                t
            }
        });
    }
}
