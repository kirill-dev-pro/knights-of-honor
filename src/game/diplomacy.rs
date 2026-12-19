//! Дипломатия (Q11) в Bevy: окно аудиенции (D), слухи (Shift+F7), бегущая строка новостей, значки
//! договоров на политической карте и раскраска фильтров «Отношения» / «Дип. отношения» (Num8 / Num9).
//!
//! Сим — `crate::sim::diplomacy*` поверх [`SimWorldRes`]. Окно рисуется своим оформлением (тёмная панель,
//! рамка, текстовые кнопки), значки договоров — свои процедурные картинки 18×18 (скрещённые мечи — война,
//! голубь — долгий мир, монеты — торговля, параллельные мечи — пакт, свиток с лентой — союз).
//!
//! Клавиши: `D` — аудиенция с державой выбранной провинции (иначе с последней / первым соседом; в окне города
//! `D` занят беспорядками), `Shift+F7` — журнал слухов (F7 без Shift — преимущества Q8).

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;

use super::load::{GameData, PolitFilter, Politmap, Session};
use super::map::MapRoot;
use super::polit::{MapMarker, castle_px, map_local};
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, BitmapText};
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind, Z_WINDOW};
use crate::data::screens::IRect;
use crate::sim::diplomacy::*;
use crate::sim::diplomacy_world::Reply;
use crate::sim::{SimTables, SimWorld};
use crate::view::polit_lut::LUT_W;
use crate::view::virtual_to_world;

/// Окно аудиенции.
pub const WIN: IRect = IRect::new(162, 96, 700, 560);
const CLOSE: IRect = IRect::new(WIN.x + WIN.w - 30, WIN.y + 8, 22, 20);
/// Журнал слухов (справа, как легенды).
pub const RUMORS: IRect = IRect::new(1024 - 380 - 6, 82, 380, 520);
const RUMORS_CLOSE: IRect = IRect::new(RUMORS.x + RUMORS.w - 30, RUMORS.y + 8, 22, 20);

const BACK: Color = Color::srgba(0.085, 0.075, 0.06, 0.97);
const FRAME: Color = Color::srgb(0.62, 0.48, 0.24);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
const TEXT: Color = Color::srgb(0.90, 0.86, 0.76);
const DIM: Color = Color::srgb(0.52, 0.48, 0.40);
const RED: Color = Color::srgb(0.92, 0.38, 0.30);
const BUTTON: Color = Color::srgba(0.22, 0.18, 0.12, 1.0);
const BUTTON_OFF: Color = Color::srgba(0.13, 0.12, 0.10, 1.0);
const SEL: Color = Color::srgba(0.55, 0.40, 0.12, 0.9);

/// Строк в списке держав на странице.
const LIST_ROWS: usize = 28;
const ROW_H: i32 = 15;
/// Строк в бегущей строке и сколько они живут (игровые мс).
const TICKER_LINES: usize = 3;
const TICKER_MS: u64 = 60_000;

/// Значки состояния пары на политкарте.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Icon {
    War,
    Peace,
    Trade,
    Nap,
    Alliance,
}

#[derive(Resource)]
struct DiploArt {
    icons: [Handle<Image>; 5],
}

impl DiploArt {
    fn get(&self, i: Icon) -> Handle<Image> {
        self.icons[i as usize].clone()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Mode {
    #[default]
    Main,
    Offer,
    Demand,
    Peace,
    Third(bool),
    Call,
}

/// Состояние окна аудиенции.
#[derive(Resource, Default, Debug)]
struct DiploUi {
    target: Option<usize>,
    mode: Mode,
    page: usize,
    msg: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Select(usize),
    Page(i32),
    Mode(Mode),
    Propose(Proposal),
    War,
    BreakAll,
    BreakTrade,
    BreakNap,
    BreakAlliance,
    Answer(usize, bool),
    Independence,
    Grant,
}

#[derive(Clone, Debug)]
struct Hit {
    rect: IRect,
    act: Option<Act>,
    tip: String,
}

#[derive(Resource, Default)]
struct DiploHits(Vec<Hit>);

#[derive(Component)]
struct DiploContent;

#[derive(Component)]
struct RumorsContent;

#[derive(Component)]
struct DiploIcon;

#[derive(Component)]
struct Ticker;

pub struct DiplomacyPlugin;

impl Plugin for DiplomacyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DiploUi>()
            .init_resource::<DiploHits>()
            .add_systems(Startup, spawn_diplomacy_ui)
            .add_systems(
                Update,
                (
                    diplomacy_setup,
                    diplomacy_keys,
                    diplomacy_input,
                    rebuild_audience,
                    rebuild_rumors,
                    update_ticker,
                    update_icons,
                )
                    .chain()
                    .after(super::ui::ui_clicks),
            );
    }
}

// ---------------------------------------------------------------------------------------------
// старт
// ---------------------------------------------------------------------------------------------

/// Значок 18×18: простые фигуры пикселями.
fn icon_image(kind: Icon) -> Image {
    const N: usize = 18;
    let mut px = vec![0u8; N * N * 4];
    let mut put = |x: i32, y: i32, c: [u8; 4]| {
        if (0..N as i32).contains(&x) && (0..N as i32).contains(&y) {
            let i = (y as usize * N + x as usize) * 4;
            px[i..i + 4].copy_from_slice(&c);
        }
    };
    let dark = [30, 22, 14, 255];
    let steel = [215, 220, 228, 255];
    let gold = [222, 178, 70, 255];
    // тёмная полупрозрачная подложка-круг: значок читается на любой заливке политкарты
    for y in 0..N as i32 {
        for x in 0..N as i32 {
            let (dx, dy) = (2 * x - 17, 2 * y - 17);
            if dx * dx + dy * dy <= 17 * 17 {
                put(x, y, [24, 18, 12, 170]);
            }
        }
    }
    match kind {
        Icon::War => {
            for i in 2..16 {
                for d in -1..=1 {
                    put(i + d, i, dark);
                    put(17 - i + d, i, dark);
                }
                put(i, i, steel);
                put(17 - i, i, steel);
            }
            for (x, y) in [(3, 13), (4, 12), (14, 13), (13, 12), (2, 15), (15, 15)] {
                put(x, y, gold);
            }
        }
        Icon::Peace => {
            let white = [250, 250, 245, 255];
            for y in 0..N as i32 {
                for x in 0..N as i32 {
                    let (dx, dy) = (x - 8, y - 10);
                    let body = dx * dx * 4 + dy * dy * 9 <= 150;
                    let head = (x - 14) * (x - 14) + (y - 7) * (y - 7) <= 5;
                    let wing =
                        (3..=9).contains(&y) && (5..=10).contains(&x) && (x - 5) >= (9 - y) / 2;
                    if body || head || wing {
                        put(x, y, white);
                    } else if (dx * dx * 4 + dy * dy * 9) <= 190 {
                        put(x, y, dark);
                    }
                }
            }
            put(14, 6, dark);
            put(16, 8, gold);
            put(17, 8, gold);
        }
        Icon::Trade => {
            for (cx, cy) in [(6, 11), (11, 7), (12, 13)] {
                for y in 0..N as i32 {
                    for x in 0..N as i32 {
                        let d = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                        if d <= 16 {
                            put(x, y, if d >= 12 { dark } else { gold });
                        }
                    }
                }
            }
        }
        Icon::Nap => {
            for x0 in [5, 12] {
                for y in 1..17 {
                    put(x0 - 1, y, dark);
                    put(x0 + 1, y, dark);
                    put(x0, y, steel);
                }
                for dx in -3..=3 {
                    put(x0 + dx, 12, gold);
                }
                put(x0, 14, gold);
                put(x0, 15, gold);
            }
        }
        Icon::Alliance => {
            let paper = [236, 222, 186, 255];
            let red = [180, 30, 26, 255];
            for y in 3..15 {
                for x in 2..16 {
                    let edge = y == 3 || y == 14 || x == 2 || x == 15;
                    put(x, y, if edge { dark } else { paper });
                }
            }
            for y in 2..16 {
                put(1, y, dark);
                put(16, y, dark);
            }
            for i in 0..12 {
                put(4 + i, 4 + i * 10 / 12, red);
                put(4 + i, 5 + i * 10 / 12, red);
            }
            for (x, y) in [(9, 9), (8, 9), (9, 10), (8, 10)] {
                put(x, y, gold);
            }
        }
    }
    Image::new(
        Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        px,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn panel(commands: &mut Commands, kind: WinKind, rect: IRect, close: IRect, z: f32) -> Entity {
    let root = commands
        .spawn((
            UiWindow {
                kind,
                rect,
                close: Some(close),
            },
            Transform::from_translation(
                virtual_to_world(Vec2::new(rect.x as f32, rect.y as f32)).extend(z),
            ),
            Visibility::Hidden,
        ))
        .id();
    let (w, h) = (rect.w as f32, rect.h as f32);
    for (x, y, sw, sh, c) in [(-2.0, 2.0, w + 4.0, h + 4.0, FRAME), (0.0, 0.0, w, h, BACK)] {
        commands.spawn((
            ChildOf(root),
            Sprite::from_color(c, Vec2::new(sw, sh)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(x, y, if c == FRAME { 0.0 } else { 0.1 }),
        ));
    }
    commands.spawn((
        ChildOf(root),
        BitmapText::new("×", "mon_cor_18").color(GOLD),
        Transform::from_xyz(
            (close.x - rect.x + 5) as f32,
            -((close.y - rect.y) as f32),
            0.5,
        ),
    ));
    root
}

fn spawn_diplomacy_ui(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let icons = [
        Icon::War,
        Icon::Peace,
        Icon::Trade,
        Icon::Nap,
        Icon::Alliance,
    ]
    .map(|i| images.add(icon_image(i)));
    commands.insert_resource(DiploArt { icons });
    let z = Z_WINDOW + 2.0 * WinKind::ALL.len() as f32 + 4.0;
    let root = panel(&mut commands, WinKind::Diplomacy, WIN, CLOSE, z);
    commands.spawn((
        ChildOf(root),
        DiploContent,
        Transform::from_xyz(0.0, 0.0, 0.5),
        Visibility::Inherited,
    ));
    let root = panel(
        &mut commands,
        WinKind::Rumors,
        RUMORS,
        RUMORS_CLOSE,
        z - 1.0,
    );
    commands.spawn((
        ChildOf(root),
        RumorsContent,
        Transform::from_xyz(0.0, 0.0, 0.5),
        Visibility::Inherited,
    ));
    commands.spawn((
        Ticker,
        BitmapText::new("", "arial_10")
            .color(Color::WHITE)
            .shadow(Color::BLACK)
            .width(640.0),
        Transform::from_translation(
            virtual_to_world(Vec2::new(70.0, 652.0)).extend(super::hud::Z_HUD_TEXT + 2.0),
        ),
    ));
}

/// Максимальная ширина пролива (px политкарты 1400×1400) для морской смежности
/// (`PoliticalMap::sea_adjacency`). Замерено по realms.bmp: Дувр (Kent↔Normandy) ≤16,
/// Дания~Швеция 40, Оранто 48, Крит~Hellas 56–64; при 96 открывается всё Средиземноморье
/// (Сицилия~Тунис, Италия~Тунис), но лезут Каспий с Персидским заливом. 64 — минимум,
/// при котором ни одна провинция не остаётся без соседей (иначе висящий один Крит).
/// Англия и Сицилия в 1000-м и так имеют сухопутных соседей (Нормандия, Апулия),
/// поэтому морская смежность — для Крита, Кипра и морских держав. Число правится
/// калибровкой в VM.
const SEA_NEIGHBOUR_PX: u32 = 64;

/// Смежность провинций — в ядро (соседи для ИИ), когда есть и мир, и карта.
fn diplomacy_setup(
    pm: Option<Res<Politmap>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let (Some(pm), Some(tables), Some(mut world)) = (pm, tables, world) else {
        return;
    };
    if world.diplomacy.adjacency.is_empty() {
        // «индекс = id − 1» + морская смежность проливов и островов — иначе островная
        // держава никогда не становится кандидатом ИИ; сдвиг и море — в
        // `PoliticalMap::diplomacy_adjacency` (без сдвига ядро читало соседей
        // предыдущей провинции — off-by-one)
        let adj = pm.map.diplomacy_adjacency(&pm.adjacency, SEA_NEIGHBOUR_PX);
        world.set_adjacency(
            adj.into_iter()
                .map(|v| v.into_iter().map(|p| p as u16).collect())
                .collect(),
        );
    }
    if !world.diplomacy.ready {
        world.init_diplomacy(&tables);
        info!(
            "дипломатия: отношения заведены, держав {}, вассалов {}",
            world.kingdoms.len(),
            (0..world.kingdoms.len()).filter(|&k| world.is_vassal(k)).count()
        );
    }
}

// ---------------------------------------------------------------------------------------------
// клавиши и щелчки
// ---------------------------------------------------------------------------------------------

fn kingdom_ru(data: &GameData, session: &Session, k: usize) -> String {
    session
        .setup(&data.world)
        .kingdoms
        .get(k)
        .map_or_else(|| "?".into(), |x| x.name.ru.clone())
}

fn province_ru(data: &GameData, id: crate::data::politmap::ProvinceId) -> String {
    data.world
        .province(id)
        .map_or_else(|| "?".into(), |p| p.name.ru.clone())
}

fn diplomacy_keys(
    keys: Res<ButtonInput<KeyCode>>,
    world: Option<Res<SimWorldRes>>,
    session: Option<Res<Session>>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<DiploUi>,
) {
    let (Some(world), Some(session)) = (world, session) else {
        return;
    };
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if shift && keys.just_pressed(KeyCode::F7) {
        open.toggle(WinKind::Rumors);
    }
    if !keys.just_pressed(KeyCode::KeyD) || shift || open.is_open(WinKind::Town) {
        return;
    }
    if open.is_open(WinKind::Diplomacy) {
        open.close(WinKind::Diplomacy);
        return;
    }
    let Some(p) = world.player else { return };
    let picked = session
        .selected
        .and_then(|id| world.province(id))
        .and_then(|pr| pr.owner)
        .filter(|&o| o != p && world.alive(o));
    let target = picked
        .or(ui.target.filter(|&k| world.alive(k) && k != p))
        .or_else(|| world.neighbours(p).into_iter().find(|&o| o != p));
    ui.target = target;
    ui.mode = Mode::Main;
    ui.msg.clear();
    open.open(WinKind::Diplomacy);
}

fn reply_text(r: Reply, who: &str, p: &Proposal) -> String {
    match r {
        Reply::Accepted => format!("{who}: согласие — {}.", p.name_ru()),
        Reply::Refused => format!("{who} отвечает отказом ({}).", p.name_ru()),
        Reply::Queued => "Предложение отправлено.".into(),
    }
}

#[allow(clippy::too_many_arguments)]
fn diplomacy_input(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    hits: Res<DiploHits>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    open: Res<OpenWindows>,
    mut ui: ResMut<DiploUi>,
) {
    if !buttons.just_pressed(MouseButton::Left) || !open.is_open(WinKind::Diplomacy) {
        return;
    }
    let (Some(tables), Some(mut world), Some(data), Some(session)) = (tables, world, data, session)
    else {
        return;
    };
    let Some(v) = pointer.cursor else { return };
    if !WIN.contains(v.x, v.y) {
        return;
    }
    let Some(act) = hits
        .0
        .iter()
        .find(|h| h.rect.contains(v.x, v.y))
        .and_then(|h| h.act)
    else {
        return;
    };
    let Some(p) = world.player else { return };
    let t: &SimTables = &tables;
    let target = ui.target;
    let who = target.map_or_else(String::new, |k| kingdom_ru(&data, &session, k));
    let msg = match act {
        Act::Select(k) => {
            ui.target = Some(k);
            ui.mode = Mode::Main;
            ui.msg.clear();
            return;
        }
        Act::Page(d) => {
            ui.page = (ui.page as i32 + d).max(0) as usize;
            return;
        }
        Act::Mode(m) => {
            ui.mode = m;
            ui.msg.clear();
            return;
        }
        Act::Propose(prop) => {
            let Some(k) = target else { return };
            ui.mode = Mode::Main;
            match world.propose(t, p, k, prop) {
                Ok(r) => reply_text(r, &who, &prop),
                Err(e) => e.text_ru(),
            }
        }
        Act::War => {
            let Some(k) = target else { return };
            match world.dipl_declare_war(t, p, k) {
                Ok(()) => format!("Мы объявили войну: {who}."),
                Err(e) => e.text_ru(),
            }
        }
        Act::BreakAll => {
            let Some(k) = target else { return };
            world.break_all(t, p, k);
            format!("Все отношения с державой {who} разорваны.")
        }
        Act::BreakTrade | Act::BreakNap | Act::BreakAlliance => {
            let Some(k) = target else { return };
            let r = match act {
                Act::BreakTrade => world.break_trade(t, p, k),
                Act::BreakNap => world.break_nap(t, p, k),
                _ => world.break_alliance(t, p, k),
            };
            match r {
                Ok(()) => "Договор разорван.".into(),
                Err(e) => e.text_ru(),
            }
        }
        Act::Answer(i, yes) => {
            let from = world.diplomacy.offers.get(i).map(|o| (o.from, o.proposal));
            match (world.answer_offer(t, i, yes), from) {
                (Ok(_), Some((f, prop))) => format!(
                    "{}: {} — {}.",
                    kingdom_ru(&data, &session, f),
                    prop.name_ru(),
                    if yes {
                        "принято"
                    } else {
                        "отклонено"
                    }
                ),
                (Err(e), _) => e.text_ru(),
                _ => return,
            }
        }
        Act::Independence => match world.claim_independence(t, p) {
            Ok(b) => format!(
                "Мы объявили независимость — война с державой {}.",
                kingdom_ru(&data, &session, b)
            ),
            Err(e) => e.text_ru(),
        },
        Act::Grant => {
            let Some(k) = target else { return };
            match world.grant_independence(t, p, k) {
                Ok(()) => format!("{who} получает независимость."),
                Err(e) => e.text_ru(),
            }
        }
    };
    info!("дипломатия: {act:?} → {msg}");
    ui.msg = msg;
}

// ---------------------------------------------------------------------------------------------
// рисование
// ---------------------------------------------------------------------------------------------

struct Paint<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    parent: Entity,
    origin: (i32, i32),
    hits: Vec<Hit>,
}

impl Paint<'_, '_, '_> {
    fn fill(&mut self, color: Color, x: i32, y: i32, w: i32, h: i32, z: f32) {
        self.commands.spawn((
            ChildOf(self.parent),
            Sprite::from_color(color, Vec2::new(w as f32, h as f32)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(x as f32, -y as f32, z),
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        x: i32,
        y: i32,
        w: f32,
        a: Align,
    ) {
        self.commands.spawn((
            ChildOf(self.parent),
            BitmapText::new(s, font).color(color).align(a).width(w),
            Transform::from_xyz(x as f32, -y as f32, 0.6),
        ));
    }

    fn hit(&mut self, x: i32, y: i32, w: i32, h: i32, act: Option<Act>, tip: impl Into<String>) {
        self.hits.push(Hit {
            rect: IRect::new(self.origin.0 + x, self.origin.1 + y, w, h),
            act,
            tip: tip.into(),
        });
    }

    /// Кнопка-строка: подложка, подпись, щелчок; `act = None` — погашена.
    fn button(&mut self, x: i32, y: i32, w: i32, label: &str, act: Option<Act>, tip: &str) {
        let on = act.is_some();
        self.fill(if on { BUTTON } else { BUTTON_OFF }, x, y, w, 19, 0.3);
        self.fill(if on { FRAME } else { DIM }, x, y + 18, w, 1, 0.35);
        self.text(
            label,
            "arial_10",
            if on { GOLD } else { DIM },
            x + 6,
            y + 4,
            (w - 8) as f32,
            Align::Left,
        );
        self.hit(x, y, w, 19, act, tip);
    }
}

fn rel_color(v: i32) -> Color {
    let f = (v as f32 + 1000.0) / 2000.0;
    Color::srgb(0.85 - 0.5 * f, 0.30 + 0.5 * f, 0.25)
}

fn mmss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Надпись-оценка ответа ИИ.
fn verdict_tip(w: &SimWorld, t: &SimTables, p: usize, k: usize, prop: &Proposal) -> String {
    if matches!(prop, Proposal::Gift(_)) {
        return "Подарки принимают всегда.".into();
    }
    let v = w.dipl_verdict(t, p, k, prop);
    format!(
        "{} (оценка {} при пороге {})",
        if v.yes() {
            "Скорее всего согласятся"
        } else {
            "Скорее всего откажут"
        },
        v.score,
        v.threshold
    )
}

/// Кнопка предложения: доступна, если проверка проходит; подсказка — оценка или причина.
#[allow(clippy::too_many_arguments)]
fn proposal_button(
    pa: &mut Paint,
    w: &SimWorld,
    t: &SimTables,
    p: usize,
    k: usize,
    x: i32,
    y: i32,
    label: &str,
    prop: Proposal,
) {
    match w.dipl_check(t, p, k, &prop) {
        Ok(()) => {
            let tip = verdict_tip(w, t, p, k, &prop);
            pa.button(x, y, 214, label, Some(Act::Propose(prop)), &tip);
        }
        Err(e) => pa.button(x, y, 214, label, None, &e.text_ru()),
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_audience(
    mut commands: Commands,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    open: Res<OpenWindows>,
    ui: Res<DiploUi>,
    pointer: Res<UiPointer>,
    content: Option<Single<Entity, With<DiploContent>>>,
    mut hits: ResMut<DiploHits>,
    mut hint: Local<String>,
) {
    let (Some(tables), Some(world), Some(data), Some(session), Some(content)) =
        (tables, world, data, session, content)
    else {
        return;
    };
    if !open.is_open(WinKind::Diplomacy) {
        if !hits.0.is_empty() {
            hits.0.clear();
        }
        return;
    }
    // подсказка под курсором — строка внизу окна
    let tip = pointer
        .cursor
        .and_then(|v| hits.0.iter().find(|h| h.rect.contains(v.x, v.y)))
        .map(|h| h.tip.clone())
        .unwrap_or_default();
    let tip_changed = *hint != tip;
    if !(open.is_changed()
        || world.is_changed()
        || ui.is_changed()
        || session.is_changed()
        || tip_changed)
    {
        return;
    }
    *hint = tip.clone();
    let Some(p) = world.player else { return };
    let t: &SimTables = &tables;
    let w: &SimWorld = &world;
    let root = *content;
    commands.entity(root).despawn_children();
    let mut pa = Paint {
        commands: &mut commands,
        parent: root,
        origin: (WIN.x, WIN.y),
        hits: Vec::new(),
    };
    let name = |k: usize| kingdom_ru(&data, &session, k);
    let target = ui.target.filter(|&k| k != p && k < w.kingdoms.len());
    pa.text(
        match target {
            Some(k) => format!("Аудиенция — {}", name(k)),
            None => "Аудиенция".into(),
        },
        "old_eng_18",
        GOLD,
        0,
        10,
        WIN.w as f32,
        Align::Center,
    );
    pa.fill(FRAME, 12, 38, WIN.w - 24, 1, 0.3);

    // ---- список держав ----
    let mut list: Vec<usize> = (0..w.kingdoms.len())
        .filter(|&k| k != p && w.alive(k))
        .collect();
    list.sort_by_key(|&k| {
        (
            !w.at_war(p, k),
            !w.allied(p, k),
            -(w.relation(p, k) as i64),
            k,
        )
    });
    let pages = list.len().div_ceil(LIST_ROWS).max(1);
    let page = ui.page.min(pages - 1);
    pa.text("Державы", "mon_cor_14", GOLD, 14, 46, 200.0, Align::Left);
    for (i, &k) in list
        .iter()
        .skip(page * LIST_ROWS)
        .take(LIST_ROWS)
        .enumerate()
    {
        let y = 66 + i as i32 * ROW_H;
        if Some(k) == target {
            pa.fill(SEL, 10, y - 1, 214, ROW_H, 0.2);
        }
        let r = w.relation(p, k);
        pa.fill(rel_color(r), 14, y + 3, 8, 8, 0.4);
        let mark = if w.at_war(p, k) {
            "война"
        } else if w.allied(p, k) {
            "союз"
        } else if w.has_nap(p, k) {
            "пакт"
        } else if w.has_trade(p, k) {
            "торг."
        } else if w.is_vassal(k) {
            "вассал"
        } else {
            ""
        };
        pa.text(name(k), "arial_10", TEXT, 26, y, 120.0, Align::Left);
        pa.text(
            mark,
            "arial_10",
            if w.at_war(p, k) { RED } else { DIM },
            146,
            y,
            40.0,
            Align::Left,
        );
        pa.text(r.to_string(), "arial_10", TEXT, 186, y, 34.0, Align::Right);
        pa.hit(
            10,
            y - 1,
            214,
            ROW_H,
            Some(Act::Select(k)),
            RelLevel::of(r).name_ru(),
        );
    }
    let ly = 66 + LIST_ROWS as i32 * ROW_H + 2;
    if pages > 1 {
        pa.button(12, ly, 60, "  «", (page > 0).then_some(Act::Page(-1)), "");
        pa.text(
            format!("{}/{}", page + 1, pages),
            "arial_10",
            DIM,
            80,
            ly + 4,
            60.0,
            Align::Center,
        );
        pa.button(
            160,
            ly,
            60,
            "  »",
            (page + 1 < pages).then_some(Act::Page(1)),
            "",
        );
    }
    pa.fill(FRAME, 232, 46, 1, 470, 0.3);

    // ---- карточка державы ----
    let x0 = 244;
    let Some(k) = target else {
        pa.text(
            "Выберите державу слева.",
            "mon_cor_14",
            TEXT,
            x0,
            60,
            420.0,
            Align::Left,
        );
        finish(&mut pa, w, &data, &session, p, &ui, &tip);
        hits.0 = pa.hits;
        return;
    };
    let ruler = w.diplomacy.ruler(k);
    pa.text(name(k), "mon_cor_18", GOLD, x0, 46, 300.0, Align::Left);
    pa.text(
        format!("Правитель: {}", ruler.title_ru()),
        "arial_10",
        TEXT,
        x0,
        70,
        440.0,
        Align::Left,
    );
    // шкала отношений: 8 полос
    let r = w.relation(p, k);
    let (bx, by, bw) = (x0, 90, 320);
    for (i, lv) in RelLevel::ALL.iter().enumerate() {
        let c = rel_color(lv.floor() + 125);
        pa.fill(c, bx + i as i32 * bw / 8, by, bw / 8 - 1, 8, 0.3);
    }
    let mx = bx + ((r + 1000) as i64 * bw as i64 / 2000) as i32;
    pa.fill(Color::WHITE, mx - 1, by - 3, 3, 14, 0.4);
    pa.text(
        format!("Отношение к нам: {r} — {}", RelLevel::of(r).name_ru()),
        "arial_10",
        TEXT,
        x0,
        104,
        440.0,
        Align::Left,
    );
    pa.hit(
        bx,
        by - 3,
        bw,
        14,
        None,
        "От ненависти (−1000) до гармонии (+1000): восемь состояний по 250.",
    );
    // состояние
    let now = w.tick_time_ms();
    let mut status: Vec<String> = Vec::new();
    if w.at_war(p, k) {
        let since = w
            .diplomacy
            .war_since
            .get(&(p.min(k) as u16, p.max(k) as u16))
            .copied()
            .unwrap_or(now);
        status.push(format!(
            "Война с нами ({} мин)",
            now.saturating_sub(since) / 60_000
        ));
    } else {
        status.push("Мир".into());
        if let Some(left) = w.diplomacy.truce_left_ms(p, k, now) {
            status.push(format!("долгий мир ещё {}", mmss(left)));
        }
    }
    if let Some(b) = w.kingdoms[k].suzerain {
        status.push(if b == p {
            "наш вассал".into()
        } else {
            format!("вассал державы {}", name(b))
        });
    }
    if let Some(b) = w.kingdoms[p].suzerain {
        status.push(format!("мы — вассал державы {}", name(b)));
    }
    if w.kin(p, k) {
        status.push("родня по браку".into());
    }
    if w.diplomacy.has_passage(k, p, now) {
        status.push("проход войск открыт".into());
    }
    pa.text(
        status.join(" · "),
        "arial_10",
        if w.at_war(p, k) { RED } else { TEXT },
        x0,
        122,
        440.0,
        Align::Left,
    );
    // лестница договоров
    let steps = [
        ("Торговля", w.has_trade(p, k), None),
        (
            "Пакт",
            w.has_nap(p, k),
            w.diplomacy
                .nap_left_ms(p, k, now)
                .filter(|_| !w.allied(p, k))
                .map(mmss),
        ),
        ("Союз", w.allied(p, k), None),
    ];
    for (i, (label, on, timer)) in steps.iter().enumerate() {
        let x = x0 + i as i32 * 146;
        pa.fill(if *on { SEL } else { BUTTON_OFF }, x, 142, 128, 22, 0.3);
        let s = match timer {
            Some(tm) => format!("{label} ({tm})"),
            None => (*label).to_owned(),
        };
        pa.text(
            s,
            "arial_10",
            if *on { Color::WHITE } else { DIM },
            x + 6,
            147,
            120.0,
            Align::Left,
        );
        if i < 2 {
            pa.text("→", "arial_10", DIM, x + 132, 147, 12.0, Align::Left);
        }
        let tips = [
            "Торговый договор: первая ступень; открывает торговые пути купцам.",
            "Пакт о ненападении: нужен торговый договор; действует 10 минут, у друзей (≥ 500) продлевается сам.",
            "Союз: нужны торговля и пакт; союзника можно призвать на свою войну.",
        ];
        pa.hit(x, 142, 128, 22, None, tips[i]);
    }
    let d = DiplTables::from_sim(t);
    pa.text(
        format!(
            "Сила державы: {:+} · рейтинг {} (у нас {})",
            w.kingdoms[k].power,
            w.power_rating(&d, k),
            w.power_rating(&d, p)
        ),
        "arial_10",
        DIM,
        x0,
        172,
        440.0,
        Align::Left,
    );

    // ---- действия ----
    let (c1, c2, yb) = (x0, x0 + 222, 196);
    let row = |i: i32| yb + i * 23;
    let vassal_k = w.is_vassal(k);
    let vassal_p = w.is_vassal(p);
    match ui.mode {
        Mode::Main if vassal_p => {
            pa.text(
                "Вассал не ведёт своей дипломатии. Выход один — объявить независимость (это война).",
                "arial_10",
                TEXT,
                c1,
                row(0),
                440.0,
                Align::Left,
            );
            let boss = w.kingdoms[p].suzerain;
            pa.button(
                c1,
                row(2),
                214,
                "Объявить независимость",
                (boss == Some(k)).then_some(Act::Independence),
                "Война с сюзереном; Сила: нам −3, ему −1.",
            );
        }
        Mode::Main if vassal_k => {
            if w.kingdoms[k].suzerain == Some(p) {
                pa.text(
                    "Наш вассал платит нам половину дохода.",
                    "arial_10",
                    TEXT,
                    c1,
                    row(0),
                    440.0,
                    Align::Left,
                );
                pa.button(
                    c1,
                    row(1),
                    214,
                    "Даровать независимость",
                    Some(Act::Grant),
                    "Сила −2.",
                );
            } else {
                pa.text(
                    "Вассал не ведёт своей дипломатии — говорите с его сюзереном.",
                    "arial_10",
                    TEXT,
                    c1,
                    row(0),
                    440.0,
                    Align::Left,
                );
            }
        }
        Mode::Main if w.at_war(p, k) => {
            pa.button(
                c1,
                row(0),
                214,
                "Предложить мир…",
                Some(Act::Mode(Mode::Peace)),
                "Белый мир или мир с данью.",
            );
        }
        Mode::Main => {
            pa.button(
                c1,
                row(0),
                214,
                "Предложить…",
                Some(Act::Mode(Mode::Offer)),
                "Договоры, подарки, свадьба.",
            );
            pa.button(
                c1,
                row(1),
                214,
                "Потребовать…",
                Some(Act::Mode(Mode::Demand)),
                "Золото, земли, разрыв, нападение.",
            );
            let can_call = (w.allied(p, k) || w.kin(p, k)) && !w.enemies_of(p).is_empty();
            pa.button(
                c1,
                row(2),
                214,
                "Призвать союзника…",
                can_call.then_some(Act::Mode(Mode::Call)),
                "Нужен союз (или родство) и наша война.",
            );
            pa.button(
                c2,
                row(0),
                214,
                "Разорвать торговлю",
                (w.has_trade(p, k) && !w.has_nap(p, k)).then_some(Act::BreakTrade),
                "Сила −1; отношения падают по таланту «Дипломатия».",
            );
            pa.button(
                c2,
                row(1),
                214,
                "Разорвать пакт",
                (w.has_nap(p, k) && !w.allied(p, k)).then_some(Act::BreakNap),
                "Сила −2; все державы к нам −100.",
            );
            pa.button(
                c2,
                row(2),
                214,
                "Разорвать союз",
                w.allied(p, k).then_some(Act::BreakAlliance),
                "Сила −3; все державы к нам −200; остаётся пакт.",
            );
            pa.button(
                c2,
                row(3),
                214,
                "Разорвать все отношения",
                (w.has_trade(p, k) || w.has_nap(p, k)).then_some(Act::BreakAll),
                "Союз, пакт и торговля — со всеми штрафами Силы.",
            );
            pa.button(
                c2,
                row(5),
                214,
                "Объявить войну",
                Some(Act::War),
                "Пакт и торговля рвутся со штрафами; на родню −3, на друга −1, в долгий мир −5 Силы.",
            );
        }
        Mode::Offer => {
            proposal_button(
                &mut pa,
                w,
                t,
                p,
                k,
                c1,
                row(0),
                "Торговый договор",
                Proposal::Trade,
            );
            proposal_button(
                &mut pa,
                w,
                t,
                p,
                k,
                c1,
                row(1),
                "Пакт о ненападении",
                Proposal::NonAggression,
            );
            proposal_button(&mut pa, w, t, p, k, c1, row(2), "Союз", Proposal::Alliance);
            proposal_button(
                &mut pa,
                w,
                t,
                p,
                k,
                c1,
                row(3),
                "Проход войск",
                Proposal::Passage,
            );
            proposal_button(
                &mut pa,
                w,
                t,
                p,
                k,
                c1,
                row(4),
                "Королевская свадьба",
                Proposal::Marriage,
            );
            let own = session
                .selected
                .filter(|&id| w.province(id).is_some_and(|pr| pr.owner == Some(p)));
            match own {
                Some(id) => proposal_button(
                    &mut pa,
                    w,
                    t,
                    p,
                    k,
                    c1,
                    row(5),
                    &format!("Дар: провинция {}", province_ru(&data, id)),
                    Proposal::Gift(Gift::Province(id)),
                ),
                None => pa.button(
                    c1,
                    row(5),
                    214,
                    "Дар: провинция",
                    None,
                    "Выберите на карте свою провинцию (не столицу).",
                ),
            }
            for i in 0..5u8 {
                let cost = w.gift_cost(t, p, i);
                proposal_button(
                    &mut pa,
                    w,
                    t,
                    p,
                    k,
                    c2,
                    row(i as i32),
                    &format!("Дар золотом: {cost} (+{})", d.gift_rel(i as usize)),
                    Proposal::Gift(Gift::Gold(i)),
                );
            }
            pa.button(c2, row(6), 214, "Назад", Some(Act::Mode(Mode::Main)), "");
        }
        Mode::Demand => {
            for i in 0..5u8 {
                let cost = w.gift_cost(t, k, i);
                proposal_button(
                    &mut pa,
                    w,
                    t,
                    p,
                    k,
                    c1,
                    row(i as i32),
                    &format!("Золото: {cost}"),
                    Proposal::Demand(Gift::Gold(i)),
                );
            }
            let theirs = session
                .selected
                .filter(|&id| w.province(id).is_some_and(|pr| pr.owner == Some(k)));
            match theirs {
                Some(id) => proposal_button(
                    &mut pa,
                    w,
                    t,
                    p,
                    k,
                    c2,
                    row(0),
                    &format!("Провинцию {}", province_ru(&data, id)),
                    Proposal::Demand(Gift::Province(id)),
                ),
                None => pa.button(
                    c2,
                    row(0),
                    214,
                    "Провинцию",
                    None,
                    "Выберите на карте их провинцию (не столицу).",
                ),
            }
            pa.button(
                c2,
                row(1),
                214,
                "Разорвать отношения с…",
                Some(Act::Mode(Mode::Third(false))),
                "",
            );
            pa.button(
                c2,
                row(2),
                214,
                "Напасть на…",
                Some(Act::Mode(Mode::Third(true))),
                "",
            );
            pa.button(c2, row(6), 214, "Назад", Some(Act::Mode(Mode::Main)), "");
        }
        Mode::Peace => {
            let own = session
                .selected
                .filter(|&id| w.province(id).is_some_and(|pr| pr.owner == Some(p)));
            let theirs = session
                .selected
                .filter(|&id| w.province(id).is_some_and(|pr| pr.owner == Some(k)));
            proposal_button(
                &mut pa,
                w,
                t,
                p,
                k,
                c1,
                row(0),
                "Белый мир",
                Proposal::Peace(PeaceTerms::White),
            );
            let g1 = w.gift_cost(t, p, 1);
            let g3 = w.gift_cost(t, p, 3);
            proposal_button(
                &mut pa,
                w,
                t,
                p,
                k,
                c1,
                row(1),
                &format!("Мир с данью: {g1}"),
                Proposal::Peace(PeaceTerms::Give(Gift::Gold(1))),
            );
            proposal_button(
                &mut pa,
                w,
                t,
                p,
                k,
                c1,
                row(2),
                &format!("Мир с данью: {g3}"),
                Proposal::Peace(PeaceTerms::Give(Gift::Gold(3))),
            );
            match own {
                Some(id) => proposal_button(
                    &mut pa,
                    w,
                    t,
                    p,
                    k,
                    c1,
                    row(3),
                    &format!("Мир: отдать {}", province_ru(&data, id)),
                    Proposal::Peace(PeaceTerms::Give(Gift::Province(id))),
                ),
                None => pa.button(
                    c1,
                    row(3),
                    214,
                    "Мир: отдать провинцию",
                    None,
                    "Выберите на карте свою провинцию.",
                ),
            }
            proposal_button(
                &mut pa,
                w,
                t,
                p,
                k,
                c1,
                row(4),
                "Мир через брак",
                Proposal::Peace(PeaceTerms::Marriage),
            );
            proposal_button(
                &mut pa,
                w,
                t,
                p,
                k,
                c1,
                row(5),
                "Мир ценой вассалитета",
                Proposal::Peace(PeaceTerms::BecomeVassal),
            );
            let k1 = w.gift_cost(t, k, 1);
            proposal_button(
                &mut pa,
                w,
                t,
                p,
                k,
                c2,
                row(0),
                &format!("Мир, если заплатят {k1}"),
                Proposal::Peace(PeaceTerms::Demand(Gift::Gold(1))),
            );
            match theirs {
                Some(id) => proposal_button(
                    &mut pa,
                    w,
                    t,
                    p,
                    k,
                    c2,
                    row(1),
                    &format!("Мир, если отдадут {}", province_ru(&data, id)),
                    Proposal::Peace(PeaceTerms::Demand(Gift::Province(id))),
                ),
                None => pa.button(
                    c2,
                    row(1),
                    214,
                    "Мир, если отдадут провинцию",
                    None,
                    "Выберите на карте их провинцию.",
                ),
            }
            proposal_button(
                &mut pa,
                w,
                t,
                p,
                k,
                c2,
                row(2),
                "Мир, если станут вассалом",
                Proposal::Peace(PeaceTerms::DemandVassal),
            );
            pa.button(c2, row(6), 214, "Назад", Some(Act::Mode(Mode::Main)), "");
        }
        Mode::Third(attack) => {
            pa.text(
                if attack {
                    "Напасть на державу:"
                } else {
                    "Разорвать отношения с державой:"
                },
                "arial_10",
                TEXT,
                c1,
                row(0),
                400.0,
                Align::Left,
            );
            let mut i = 0;
            for x in 0..w.kingdoms.len() {
                if x == p || x == k || !w.alive(x) {
                    continue;
                }
                let prop = if attack {
                    Proposal::AttackOn(x)
                } else {
                    Proposal::BreakWith(x)
                };
                if w.dipl_check(t, p, k, &prop).is_err() {
                    continue;
                }
                if i >= 20 {
                    break;
                }
                let (cx, cy) = (
                    if i % 2 == 0 { c1 } else { c2 },
                    row(1 + i / 2) - (i / 2) * 3,
                );
                let tip = verdict_tip(w, t, p, k, &prop);
                pa.button(cx, cy, 214, &name(x), Some(Act::Propose(prop)), &tip);
                i += 1;
            }
            if i == 0 {
                pa.text(
                    "Подходящих держав нет.",
                    "arial_10",
                    DIM,
                    c1,
                    row(1),
                    400.0,
                    Align::Left,
                );
            }
            pa.button(c2, row(12), 214, "Назад", Some(Act::Mode(Mode::Main)), "");
        }
        Mode::Call => {
            pa.text(
                "Призвать на войну против:",
                "arial_10",
                TEXT,
                c1,
                row(0),
                400.0,
                Align::Left,
            );
            for (i, e) in w.enemies_of(p).into_iter().take(10).enumerate() {
                let prop = Proposal::CallToArms(e);
                match w.dipl_check(t, p, k, &prop) {
                    Ok(()) => {
                        let tip = verdict_tip(w, t, p, k, &prop);
                        pa.button(
                            c1,
                            row(1 + i as i32),
                            214,
                            &name(e),
                            Some(Act::Propose(prop)),
                            &tip,
                        );
                    }
                    Err(er) => pa.button(c1, row(1 + i as i32), 214, &name(e), None, &er.text_ru()),
                }
            }
            pa.button(c2, row(6), 214, "Назад", Some(Act::Mode(Mode::Main)), "");
        }
    }
    finish(&mut pa, w, &data, &session, p, &ui, &tip);
    hits.0 = pa.hits;
}

/// Низ окна: итог, входящие предложения, подсказка, клавиши.
fn finish(
    pa: &mut Paint,
    w: &SimWorld,
    data: &GameData,
    session: &Session,
    _p: usize,
    ui: &DiploUi,
    tip: &str,
) {
    let x0 = 244;
    if !ui.msg.is_empty() {
        pa.text(
            ui.msg.clone(),
            "mon_cor_14",
            GOLD,
            x0,
            386,
            440.0,
            Align::Left,
        );
    }
    pa.fill(FRAME, x0, 410, 444, 1, 0.3);
    pa.text(
        "Предложения нам:",
        "arial_10",
        DIM,
        x0,
        416,
        200.0,
        Align::Left,
    );
    if w.diplomacy.offers.is_empty() {
        pa.text("нет", "arial_10", DIM, x0 + 110, 416, 100.0, Align::Left);
    }
    for (i, o) in w.diplomacy.offers.iter().take(4).enumerate() {
        let y = 432 + i as i32 * 21;
        pa.text(
            format!(
                "{}: {}",
                kingdom_ru(data, session, o.from),
                o.proposal.name_ru()
            ),
            "arial_10",
            TEXT,
            x0,
            y + 4,
            280.0,
            Align::Left,
        );
        pa.button(x0 + 290, y, 74, "Принять", Some(Act::Answer(i, true)), "");
        pa.button(x0 + 370, y, 74, "Отказать", Some(Act::Answer(i, false)), "");
    }
    pa.fill(FRAME, 12, 520, WIN.w - 24, 1, 0.3);
    let line = if tip.is_empty() {
        "D — закрыть · Shift+F7 — слухи · провинция для дара или требования — щелчком по карте"
            .to_owned()
    } else {
        tip.to_owned()
    };
    pa.text(
        line,
        "arial_10",
        DIM,
        14,
        528,
        (WIN.w - 28) as f32,
        Align::Left,
    );
}

fn rebuild_rumors(
    mut commands: Commands,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    open: Res<OpenWindows>,
    content: Option<Single<Entity, With<RumorsContent>>>,
) {
    let (Some(world), Some(data), Some(session), Some(content)) = (world, data, session, content)
    else {
        return;
    };
    if !open.is_open(WinKind::Rumors) || !(open.is_changed() || world.is_changed()) {
        return;
    }
    let root = *content;
    commands.entity(root).despawn_children();
    let mut pa = Paint {
        commands: &mut commands,
        parent: root,
        origin: (RUMORS.x, RUMORS.y),
        hits: Vec::new(),
    };
    pa.text(
        "Слухи",
        "old_eng_18",
        GOLD,
        0,
        10,
        RUMORS.w as f32,
        Align::Center,
    );
    pa.fill(FRAME, 12, 38, RUMORS.w - 24, 1, 0.3);
    let name = |k: usize| kingdom_ru(&data, &session, k);
    let mut y = 46;
    for r in world.diplomacy.rumors.iter().rev().take(30) {
        let s = format!("{}  {}", mmss(r.at_ms), r.text_ru(&name(r.a), &name(r.b)));
        let c = if Some(r.a) == world.player || Some(r.b) == world.player {
            GOLD
        } else {
            TEXT
        };
        pa.text(s, "arial_10", c, 12, y, (RUMORS.w - 24) as f32, Align::Left);
        y += 15;
    }
    if world.diplomacy.rumors.is_empty() {
        pa.text("Пока тихо.", "arial_10", DIM, 12, y, 300.0, Align::Left);
    }
}

/// Бегущая строка внизу карты: свежие слухи (последняя минута игрового времени).
fn update_ticker(
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    mut ticker: Query<&mut BitmapText, With<Ticker>>,
) {
    let (Some(world), Some(data), Some(session)) = (world, data, session) else {
        return;
    };
    if !world.is_changed() {
        return;
    }
    let now = world.tick_time_ms();
    let lines: Vec<String> = world
        .diplomacy
        .rumors
        .iter()
        .rev()
        .filter(|r| now.saturating_sub(r.at_ms) <= TICKER_MS)
        .take(TICKER_LINES)
        .map(|r| {
            r.text_ru(
                &kingdom_ru(&data, &session, r.a),
                &kingdom_ru(&data, &session, r.b),
            )
        })
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let s = lines.join("\n");
    for mut t in &mut ticker {
        if t.text != s {
            t.text = s.clone();
        }
    }
}

/// Состояние пары для значка: война > союз > пакт > торговля > долгий мир.
fn pair_icon(w: &SimWorld, p: usize, k: usize) -> Option<Icon> {
    if w.at_war(p, k) {
        Some(Icon::War)
    } else if w.allied(p, k) {
        Some(Icon::Alliance)
    } else if w.has_nap(p, k) {
        Some(Icon::Nap)
    } else if w.has_trade(p, k) {
        Some(Icon::Trade)
    } else if w.diplomacy.truce_left_ms(p, k, w.tick_time_ms()).is_some() {
        Some(Icon::Peace)
    } else {
        None
    }
}

/// Значки договоров с державой игрока у столиц (только политический вид).
#[allow(clippy::too_many_arguments)]
fn update_icons(
    mut commands: Commands,
    art: Option<Res<DiploArt>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    pm: Option<Res<Politmap>>,
    session: Option<Res<Session>>,
    root: Option<Single<Entity, With<MapRoot>>>,
    icons: Query<Entity, With<DiploIcon>>,
    mut last: Local<Vec<(usize, Icon, u16)>>,
) {
    let (Some(art), Some(world), Some(data), Some(pm), Some(session), Some(root)) =
        (art, world, data, pm, session, root)
    else {
        return;
    };
    if !world.is_changed() && !session.is_changed() {
        return;
    }
    let mut now: Vec<(usize, Icon, u16)> = Vec::new();
    if let (Some(p), true) = (world.player, session.political) {
        for k in 0..world.kingdoms.len() {
            if k == p || !world.alive(k) {
                continue;
            }
            let Some(cap) = world.kingdoms[k]
                .capital
                .filter(|&c| world.province(c).is_some_and(|pr| pr.owner == Some(k)))
                .or_else(|| world.kingdoms[k].provinces.first().copied())
            else {
                continue;
            };
            if let Some(i) = pair_icon(&world, p, k) {
                now.push((k, i, cap as u16));
            }
        }
    }
    if *last == now {
        return;
    }
    for e in &icons {
        commands.entity(e).despawn();
    }
    for &(_, icon, cap) in &now {
        let Some(info) = data.world.province(cap as _) else {
            continue;
        };
        let at = map_local(castle_px(&pm, info.castle_pt)) + Vec2::new(14.0, 4.0);
        commands.spawn((
            ChildOf(*root),
            DiploIcon,
            MapMarker { min_zoom: 0.0 },
            Sprite::from_image(art.get(icon)),
            Anchor::BOTTOM_LEFT,
            Transform::from_translation(at.extend(1.8)),
        ));
    }
    *last = now;
}

// ---------------------------------------------------------------------------------------------
// фильтры политкарты
// ---------------------------------------------------------------------------------------------

/// Раскраска LUT политкарты по отношениям к игроку (Num8) или по договорам (Num9); строка 0 — цвет
/// провинции по живому владельцу. Вызывается из `polit::update_polit_layer`.
pub fn recolor_lut(lut: &mut [u8], w: &SimWorld, filter: PolitFilter) {
    let Some(p) = w.player else { return };
    for pr in &w.provinces {
        let id = pr.id as usize;
        if id >= LUT_W {
            continue;
        }
        let Some(k) = pr.owner else { continue };
        let c: [u8; 3] = if k == p {
            [200, 60, 50]
        } else if w.kingdoms[k].suzerain == Some(p) {
            [190, 120, 170]
        } else if filter == PolitFilter::Relation {
            let f = (w.relation(p, k) + 1000) as u32 * 255 / 2000;
            [(230 - f * 150 / 255) as u8, (90 + f * 130 / 255) as u8, 80]
        } else {
            match pair_icon(w, p, k) {
                Some(Icon::War) => [200, 20, 20],
                Some(Icon::Alliance) => [40, 80, 230],
                Some(Icon::Nap) => [80, 175, 235],
                Some(Icon::Trade) => [250, 185, 20],
                Some(Icon::Peace) => [150, 235, 150],
                None => [215, 210, 200],
            }
        };
        let i = id * 4;
        lut[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
}
