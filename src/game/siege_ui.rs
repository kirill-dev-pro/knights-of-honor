//! Осады и штурм (Q17) в Bevy-слое.
//!
//! * **Слой осады в боевом виде** — стены по участкам (цвет по прочности, пролом — завал), ворота,
//!   башни штурма по постройкам замка, лестницы, машины осаждающих (таран, катапульта, требюше,
//!   баллиста) с полосками прочности; строка работ сверху поля. Рисуется процедурно поверх декора Q16
//!   и под фигурками, пересобирается по подписи работ.
//! * **Строка работ** в панели боя Q15 ([`panel_works`]) и время до голода ([`mm_ss`]).
//! * **Взятие власти** — фиолетовый знак над замком провинции с лоялистами (`loyalists_ms`) и
//!   обратный отсчёт; полит-карта красит такие провинции фиолетовым ([`recolor_authority`]).
//! * **Shift+S** (отладка, смоук `web/smoke_q17.cjs`): первая — выбранная (или первая свободная)
//!   армия игрока получает отряды и машины и садится в осаду ближайшего чужого города
//!   (`SimWorld::debug_siege`); вторая, пока армия в осаде, — штурм (`assault_siege`).
//! * Вести осад — строки `осада Q17: …` в консоль и в [`BattleView::msg`] (снимки работ по боям).

use std::collections::BTreeMap;

use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::army::{SelectedArmy, strat_of};
use super::battle_ui::BattleView;
use super::battle_view::{FIELD, Scene};
use super::load::GameData;
use super::map::MapCam;
use super::sim::{SimTablesRes, SimWorldRes};
use super::strat::{StratRoot, Z_DEPTH, Z_OBJECT};
use super::text::{Align, BitmapText};
use super::ui::{OpenWindows, WinKind};
use crate::data::politmap::ProvinceId;
use crate::sim::army::{BattleId, BattleKind};
use crate::sim::siege::{SiegeWorks, WallLevel};
use crate::sim::{SimTables, SimWorld};
use crate::view::polit_lut::LUT_W;
use crate::view::strat::{depth, strat_local};
use crate::view::virtual_to_world;

/// Слой осады: над декором сцены (74 + 0,5) и под фигурками (74 + 1,0).
const Z_SIEGE: f32 = 74.55;

/// Стена на поле (координаты поля 1024 × 576): левый край, толщина.
pub const WALL_X: i32 = 720;
const WALL_W: i32 = 32;
/// Ворота посередине стены.
const GATE_Y: i32 = 256;
const GATE_H: i32 = 64;
const MARGIN: i32 = 16;

/// Курсор (виртуальные px) над воротами / над стеной вне ворот — курсоры штурма Q25 (`cursor.rs`).
pub fn wall_hit(v: Vec2) -> (bool, bool) {
    let (x, y) = (v.x as i32 - FIELD.x, v.y as i32 - FIELD.y);
    let wall = (WALL_X - 8..WALL_X + WALL_W + 8).contains(&x) && (MARGIN..FIELD.h - MARGIN).contains(&y);
    let gate = wall && (GATE_Y..GATE_Y + GATE_H).contains(&y);
    (gate, wall && !gate)
}

/// Участок стены под курсором (виртуальные px) разрушен — пролом: курсор «перелезть» вместо лестниц (Q25).
pub fn segment_down(segments: &[i64], v: Vec2) -> bool {
    let y = v.y as i32 - FIELD.y;
    segment_rects(segments.len())
        .into_iter()
        .zip(segments)
        .any(|((y0, h), &hp)| hp <= 0 && (y0..y0 + h).contains(&y))
}

/// Фиолетовый «взятия власти» (полит-карта и знак над замком).
pub const AUTHORITY_RGB: [u8; 3] = [150, 50, 200];

const LIGHT: Color = Color::srgb(0.97, 0.95, 0.80);
const RED: Color = Color::srgb(0.95, 0.35, 0.25);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
const WOOD: Color = Color::srgb(0.47, 0.33, 0.18);
const WOOD_DARK: Color = Color::srgb(0.30, 0.20, 0.10);
const SOOT: Color = Color::srgb(0.16, 0.14, 0.12);

pub struct SiegeUiPlugin;

impl Plugin for SiegeUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_layer).add_systems(
            Update,
            (debug_siege, siege_watch, siege_layer, authority_marks)
                .chain()
                .after(super::army_ui::ArmyUiSet),
        );
    }
}

// ---------------------------------------------------------------------------------------------
// строки
// ---------------------------------------------------------------------------------------------

/// «м:сс» игрового времени.
pub fn mm_ss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Строка работ: стены по участкам, ворота, пролом, лестницы и машины, атрит.
pub fn works_line(w: &SiegeWorks, ladders: u32) -> String {
    let mut v = Vec::new();
    if w.walls == WallLevel::None {
        v.push("Стен нет".to_owned());
    } else {
        let alive = w.segments.iter().filter(|&&h| h > 0).count();
        v.push(format!(
            "Стены ({}): {alive}/{}",
            w.walls.name_ru(),
            w.segments.len()
        ));
        v.push(if w.gate_down() {
            "ворота выбиты".to_owned()
        } else {
            format!("ворота {}%", pct(w.gate, w.gate_max))
        });
        if w.breached() {
            v.push("ПРОЛОМ".to_owned());
        }
    }
    let engines = w.engines.iter().filter(|e| e.hp > 0).count();
    if engines > 0 || ladders > 0 {
        v.push(format!("машин {engines}, лестниц {ladders}"));
    }
    if w.lost != [0, 0] {
        v.push(format!("атрит −{} / −{}", w.lost[0], w.lost[1]));
    }
    if w.sally.is_some() {
        v.push("вылазка!".to_owned());
    }
    v.join(" · ")
}

fn pct(hp: i64, max: i64) -> i64 {
    if max <= 0 {
        0
    } else {
        (hp.max(0) * 100 / max).min(100)
    }
}

/// Строка работ для панели боя Q15 (пусто — у боя нет осадных работ).
pub fn panel_works(t: &SimTables, w: &SimWorld, bid: BattleId) -> String {
    match w.siege_works(bid) {
        Some(x) => works_line(x, w.siege_engines_of(t, bid, "ladderman")),
        None => String::new(),
    }
}

fn province_name(data: &GameData, p: ProvinceId) -> String {
    data.world
        .province(p)
        .map_or_else(|| "?".into(), |x| x.name.ru.clone())
}

// ---------------------------------------------------------------------------------------------
// полит-карта: взятие власти
// ---------------------------------------------------------------------------------------------

/// Подпись «живых» владельцев и взятия власти: меняется — LUT полит-карты пересобирается.
pub fn authority_sig(w: &SimWorld) -> u64 {
    w.provinces.iter().fold(0u64, |h, p| {
        let v = p.owner.map_or(0, |o| o as u64 + 1) * 2 + (p.mood.loyalists_ms > 0) as u64;
        h.wrapping_mul(1_000_003).wrapping_add(v)
    })
}

/// Строка 0 LUT — цвет живого владельца (город взят — цвет нового хозяина, граница держав по нему);
/// провинция во «взятии власти» — фиолетовая со штриховкой цветом нового хозяина.
pub fn recolor_authority(
    lut: &mut [u8],
    w: &SimWorld,
    colors: &dyn Fn(usize) -> Option<[u8; 3]>,
    setup_owner: &dyn Fn(usize) -> Option<usize>,
) {
    for p in &w.provinces {
        let id = p.id as usize;
        if id >= LUT_W {
            continue;
        }
        let Some(k) = p.owner else { continue };
        let Some(c) = colors(k) else { continue };
        if setup_owner(id) != Some(k) {
            lut[id * 4..id * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            let r3 = (3 * LUT_W + id) * 4;
            lut[r3 + 1] = (k + 1).min(255) as u8;
        }
        if p.mood.loyalists_ms > 0 {
            let [r, g, b] = AUTHORITY_RGB;
            lut[id * 4..id * 4 + 4].copy_from_slice(&[r, g, b, 255]);
            let r1 = (LUT_W + id) * 4;
            lut[r1..r1 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// отладка Shift+S
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn debug_siege(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    data: Option<Res<GameData>>,
    mut selected: ResMut<SelectedArmy>,
    mut view: ResMut<BattleView>,
    mut open: ResMut<OpenWindows>,
    mut cam: ResMut<MapCam>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if !(shift && keys.just_pressed(KeyCode::KeyS)) {
        return;
    }
    let (Some(tables), Some(mut world), Some(data)) = (tables, world, data) else {
        return;
    };
    let w = &mut world.0;
    let Some(k) = w.player else { return };
    // вторая: армия игрока уже в осаде — штурм
    let besieging = w
        .armies
        .battles
        .values()
        .find(|b| {
            b.kind == BattleKind::Siege
                && b.attackers
                    .iter()
                    .any(|a| w.armies.get(*a).is_some_and(|x| x.owner == Some(k)))
        })
        .map(|b| b.id);
    if let Some(bid) = besieging {
        view.msg = match w.assault_siege(&tables, bid) {
            Ok(()) => {
                info!("осада Q17: штурм {bid}");
                "Штурм!".into()
            }
            Err(e) => super::army::err_text(&e),
        };
        view.battle = Some(bid);
        return;
    }
    let own = selected
        .0
        .filter(|id| {
            w.armies
                .get(*id)
                .is_some_and(|a| a.owner == Some(k) && a.in_battle().is_none())
        })
        .or_else(|| {
            w.armies
                .of_kingdom(k)
                .find(|a| a.in_battle().is_none() && a.pos != [0, 0])
                .map(|a| a.id)
        });
    let Some(id) = own else {
        view.msg = "осада Q17: нет свободной армии.".into();
        return;
    };
    match w.debug_siege(&tables, id) {
        Ok(bid) => {
            let b = &w.armies.battles[&bid];
            let (p, pos) = (b.province, b.pos);
            let works = panel_works(&tables, w, bid);
            info!(
                "осада Q17: осада {bid} — {}, армия {id}, провинция {p}; {works}",
                province_name(&data, p)
            );
            selected.0 = Some(id);
            view.battle = Some(bid);
            view.msg.clear();
            open.open(WinKind::Army);
            open.open(WinKind::Battle);
            cam.0.center_on(strat_of(pos));
        }
        Err(e) => view.msg = format!("осада Q17: {e}"),
    }
}

// ---------------------------------------------------------------------------------------------
// вести осад
// ---------------------------------------------------------------------------------------------

/// Снимок работ боя: пролом, ворота, атрит (десятки солдат), машин разбито, вылазок.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Snap {
    breach: bool,
    gate: bool,
    lost: u32,
    wrecked: usize,
    sallies: u32,
    sally: bool,
}

fn snap(w: &SiegeWorks) -> Snap {
    Snap {
        breach: w.breached(),
        gate: w.gate_down(),
        lost: (w.lost[0] + w.lost[1]) / 10,
        wrecked: w.engines.iter().filter(|e| e.hp <= 0).count(),
        sallies: w.sallies,
        sally: w.sally.is_some(),
    }
}

fn siege_watch(
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    mut view: ResMut<BattleView>,
    mut seen: Local<BTreeMap<BattleId, Snap>>,
    mut taken: Local<Option<(usize, u64)>>,
) {
    let (Some(world), Some(data)) = (world, data) else {
        return;
    };
    let w = &world.0;
    let player = w.player;
    let mine = |bid: BattleId| {
        w.armies.battles.get(&bid).is_some_and(|b| {
            b.attackers
                .iter()
                .chain(&b.defenders)
                .any(|a| w.armies.get(*a).is_some_and(|x| x.owner == player))
                || b.defender_kingdom == player
        })
    };
    for (&bid, x) in &w.sieges.works {
        let now = snap(x);
        let was = seen.insert(bid, now).unwrap_or_default();
        if was == now {
            continue;
        }
        let name = province_name(&data, x.province);
        let mut say = |s: String| {
            info!("осада Q17: {bid} {s}");
            if mine(bid) {
                view.msg = format!("{name}: {s}");
            }
        };
        if now.lost > was.lost && was.lost == 0 {
            say(format!(
                "атрит — осаждающие −{}, гарнизон −{}",
                x.lost[0], x.lost[1]
            ));
        }
        if now.breach && !was.breach {
            say(format!("пролом в стене ({})", x.walls.name_ru()));
        }
        if now.gate && !was.gate {
            say("ворота выбиты".into());
        }
        if now.wrecked > was.wrecked {
            say(format!("башни разбили машину (всего {})", now.wrecked));
        }
        if now.sallies > was.sallies {
            say("вылазка гарнизона".into());
        } else if was.sally && !now.sally {
            say("вылазку отбили — осада продолжается".into());
        }
    }
    seen.retain(|b, _| w.sieges.works.contains_key(b));
    let last = w
        .sieges
        .taken
        .last()
        .map(|t| (w.sieges.taken.len(), t.at_ms));
    if last != *taken {
        if (taken.is_some() || last.is_some_and(|(_, at)| at + 5_000 >= w.armies.time_ms))
            && let Some(t) = w.sieges.taken.last()
        {
            {
                let authority = w.province(t.province).map_or(0, |p| p.mood.loyalists_ms);
                let s = format!(
                    "город {} взят — взятие власти {}",
                    province_name(&data, t.province),
                    mm_ss(authority)
                );
                info!("осада Q17: {s}");
                if Some(t.kingdom) == player {
                    view.msg = s;
                }
            }
        }
        *taken = last;
    }
}

// ---------------------------------------------------------------------------------------------
// слой осады в боевом виде
// ---------------------------------------------------------------------------------------------

#[derive(Component)]
struct SiegeLayer;

fn spawn_layer(mut commands: Commands) {
    commands.spawn((
        SiegeLayer,
        Transform::from_translation(
            virtual_to_world(Vec2::new(0.0, FIELD.y as f32)).extend(Z_SIEGE),
        ),
        Visibility::Hidden,
    ));
}

/// Участки стены: (y, высота) по номеру (три над воротами, три под ними).
pub fn segment_rects(n: usize) -> Vec<(i32, i32)> {
    if n == 0 {
        return Vec::new();
    }
    let top = n.div_ceil(2);
    let bottom = n - top;
    let mut v = Vec::with_capacity(n);
    let h_top = (GATE_Y - MARGIN) / top as i32;
    for i in 0..top {
        v.push((MARGIN + i as i32 * h_top, h_top));
    }
    if bottom > 0 {
        let y0 = GATE_Y + GATE_H;
        let h_bot = (576 - MARGIN - y0) / bottom as i32;
        for i in 0..bottom {
            v.push((y0 + i as i32 * h_bot, h_bot));
        }
    }
    v
}

/// Места башен по стене: у ворот, по краям, затем на стыках участков.
pub fn tower_ys(n: usize) -> Vec<i32> {
    let spots = [
        GATE_Y - 48,
        GATE_Y + GATE_H,
        MARGIN - 8,
        576 - MARGIN - 40,
        GATE_Y / 2 - 24,
        (GATE_Y + GATE_H + 576) / 2 - 24,
    ];
    spots.iter().copied().take(n).collect()
}

struct Draw<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    parent: Entity,
}

impl Draw<'_, '_, '_> {
    fn fill(&mut self, color: Color, x: i32, y: i32, w: i32, h: i32, z: f32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.commands.spawn((
            ChildOf(self.parent),
            Sprite::from_color(color, Vec2::new(w as f32, h as f32)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(x as f32, -y as f32, z),
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn slant(&mut self, color: Color, x: f32, y: f32, len: f32, width: f32, angle: f32, z: f32) {
        self.commands.spawn((
            ChildOf(self.parent),
            Sprite::from_color(color, Vec2::new(len, width)),
            Anchor::CENTER_LEFT,
            Transform::from_xyz(x, -y, z).with_rotation(Quat::from_rotation_z(angle)),
        ));
    }

    fn text(&mut self, s: impl Into<String>, color: Color, x: i32, y: i32, width: f32) {
        self.commands.spawn((
            ChildOf(self.parent),
            BitmapText::new(s, "mon_cor_14")
                .color(color)
                .align(Align::Left)
                .shadow(Color::BLACK)
                .width(width),
            Transform::from_xyz(x as f32, -y as f32, 0.4),
        ));
    }

    fn bar(&mut self, x: i32, y: i32, w: i32, frac: f32) {
        self.fill(Color::BLACK, x - 1, y - 1, w + 2, 6, 0.30);
        let c = Color::srgb(1.0 - frac, 0.25 + 0.6 * frac, 0.15);
        self.fill(c, x, y, (w as f32 * frac).round() as i32, 4, 0.31);
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> Color {
    Color::srgb(
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    )
}

/// Что видно на слое: бой, тип, стены, участки и ворота (по 5 %), машины (вид и прочность по 10 %),
/// лестницы, башни.
type LayerSig = (BattleId, BattleKind, Vec<i64>, u32, usize);

#[allow(clippy::too_many_arguments)]
fn siege_layer(
    mut commands: Commands,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    scene: Res<Scene>,
    layer: Option<Single<(Entity, &mut Visibility), With<SiegeLayer>>>,
    mut last: Local<Option<LayerSig>>,
) {
    let Some(layer) = layer else { return };
    let (root, mut vis) = layer.into_inner();
    let (Some(tables), Some(world)) = (tables, world) else {
        return;
    };
    let w = &world.0;
    let b = scene.battle.and_then(|bid| w.armies.battles.get(&bid));
    let works = b.and_then(|b| w.siege_works(b.id));
    let (Some(b), Some(x)) = (b, works) else {
        vis.set_if_neq(Visibility::Hidden);
        if last.is_some() {
            *last = None;
            commands.entity(root).despawn_children();
        }
        return;
    };
    vis.set_if_neq(Visibility::Inherited);
    let ladders = w.siege_engines_of(&tables, b.id, "ladderman");
    let fort = w.fortification(&tables, b.province);
    let mut q: Vec<i64> = vec![x.walls as i64, x.sally.is_some() as i64];
    q.extend(x.segments.iter().map(|&h| pct(h, x.segment_max) / 5));
    q.push(pct(x.gate, x.gate_max) / 5);
    for e in &x.engines {
        q.push(e.unit as i64 * 100 + pct(e.hp, e.max) / 10);
    }
    let lost = (x.lost[0] + x.lost[1]) as i64;
    q.push(lost);
    let sig = (b.id, b.kind, q, ladders, fort.towers.len());
    if last.as_ref() == Some(&sig) {
        return;
    }
    *last = Some(sig);
    commands.entity(root).despawn_children();
    let mut d = Draw {
        commands: &mut commands,
        parent: root,
    };
    draw_town(&mut d);
    draw_walls(&mut d, x);
    // башни штурма по постройкам: баллистные — золотой флажок, с катапультой — красный
    let catapult_tower = tables.army.unit("catapult tower");
    for (i, y) in tower_ys(fort.towers.len()).into_iter().enumerate() {
        let stone = Color::srgb(0.46, 0.43, 0.39);
        d.fill(SOOT, WALL_X - 9, y - 1, WALL_W + 18, 50, 0.12);
        d.fill(stone, WALL_X - 8, y, WALL_W + 16, 48, 0.13);
        for m in 0..4 {
            d.fill(
                Color::srgb(0.58, 0.55, 0.50),
                WALL_X - 8 + m * 13,
                y,
                7,
                6,
                0.14,
            );
        }
        let flag = if Some(fort.towers[i]) == catapult_tower {
            RED
        } else {
            GOLD
        };
        d.fill(WOOD_DARK, WALL_X + 14, y - 14, 2, 16, 0.14);
        d.fill(flag, WALL_X + 16, y - 14, 10, 6, 0.14);
    }
    // лестницы у стены — только в штурме
    if b.kind == BattleKind::TownAssault && x.sally.is_none() && x.walls != WallLevel::None {
        let rects = segment_rects(x.segments.len());
        for i in 0..ladders.min(rects.len() as u32) as usize {
            let (y, h) = rects[[0, 5, 2, 3, 1, 4][i % 6].min(rects.len() - 1)];
            let yy = (y + h / 2) as f32;
            let x0 = (WALL_X - 34) as f32;
            let ang = 0.30;
            d.slant(WOOD, x0, yy - 6.0, 40.0, 3.0, ang, 0.2);
            d.slant(WOOD, x0, yy + 6.0, 40.0, 3.0, ang, 0.2);
            for r in 0..5 {
                let t = 6.0 + r as f32 * 7.0;
                d.fill(
                    WOOD_DARK,
                    (x0 + t * ang.cos()) as i32,
                    (yy - 6.0 - t * ang.sin()) as i32,
                    2,
                    12,
                    0.21,
                );
            }
        }
    }
    draw_engines(&mut d, &tables, x);
    // строка работ над полем
    let line = works_line(x, ladders);
    let breach = x.breached() || x.gate_down();
    // строка работ — внизу поля (сверху — «Выйти» и медальоны HUD)
    d.fill(Color::srgba(0.0, 0.0, 0.0, 0.55), 6, 550, 640, 20, 0.35);
    d.text(line, if breach { RED } else { LIGHT }, 12, 553, 630.0);
    if let Some(i) = x.segments.iter().position(|&h| h <= 0) {
        let (y, h) = segment_rects(x.segments.len())[i];
        d.text("ПРОЛОМ", RED, WALL_X - 76, y + h / 2 - 7, 70.0);
    }
    if x.gate_down() {
        d.text("ворота выбиты", RED, WALL_X - 150, GATE_Y - 22, 140.0);
    }
}

/// Город за стеной: улицы и дома с крышами (процедурно, по хешу места).
fn draw_town(d: &mut Draw) {
    d.fill(
        Color::srgb(0.55, 0.50, 0.40),
        WALL_X + WALL_W,
        0,
        1024 - WALL_X - WALL_W,
        576,
        0.05,
    );
    for i in 0..18 {
        let col = i % 3;
        let row = i / 3;
        let x = WALL_X + WALL_W + 34 + col * 80 + (row % 2) * 20;
        let y = 18 + row * 92;
        let roof = if (i * 7) % 3 == 0 {
            Color::srgb(0.55, 0.22, 0.15)
        } else {
            Color::srgb(0.38, 0.30, 0.24)
        };
        d.fill(Color::srgb(0.80, 0.74, 0.62), x, y + 14, 44, 30, 0.06);
        d.fill(roof, x - 4, y, 52, 16, 0.07);
        d.fill(SOOT, x + 18, y + 30, 8, 14, 0.07);
    }
}

/// Стена по участкам (цвет по прочности, трещины, пролом — завал) и ворота.
fn draw_walls(d: &mut Draw, x: &SiegeWorks) {
    if x.walls == WallLevel::None {
        return;
    }
    let (hi, lo, thick) = match x.walls {
        WallLevel::Palisade => ([0.55, 0.40, 0.22], [0.30, 0.20, 0.10], WALL_W - 12),
        WallLevel::Bulwark => ([0.50, 0.48, 0.45], [0.25, 0.24, 0.22], WALL_W + 8),
        _ => ([0.66, 0.63, 0.57], [0.32, 0.30, 0.27], WALL_W),
    };
    let x0 = WALL_X + (WALL_W - thick) / 2;
    for (i, (y, h)) in segment_rects(x.segments.len()).into_iter().enumerate() {
        let hp = x.segments[i];
        if hp <= 0 {
            // пролом: завал камней, проход
            for k in 0..7 {
                let rx = x0 - 10 + (k * 13) % (thick + 16);
                let ry = y + 6 + (k * 23) % (h - 14).max(1);
                d.fill(mix(lo, hi, 0.4), rx, ry, 10, 8, 0.10);
            }
            continue;
        }
        let f = (hp as f32 / x.segment_max.max(1) as f32).clamp(0.0, 1.0);
        d.fill(SOOT, x0 - 1, y - 1, thick + 2, h + 2, 0.08);
        d.fill(mix(lo, hi, f), x0, y, thick, h, 0.09);
        // зубцы с внешней стороны
        for m in 0..(h / 14) {
            d.fill(mix(lo, hi, f * 0.9), x0 - 5, y + 3 + m * 14, 5, 8, 0.09);
        }
        // трещины по урону
        let cracks = ((1.0 - f) * 4.0) as i32;
        for c in 0..cracks {
            d.fill(
                SOOT,
                x0 + 4 + c * 6,
                y + 8 + (c * 17) % (h - 16).max(1),
                3,
                12,
                0.10,
            );
        }
    }
    // ворота
    let gx = x0 + 2;
    let gw = thick - 4;
    if x.gate_down() {
        d.fill(SOOT, gx, GATE_Y + 6, gw, GATE_H - 12, 0.09);
        d.fill(WOOD_DARK, gx - 12, GATE_Y + 20, 14, 4, 0.10);
        d.fill(WOOD_DARK, gx - 8, GATE_Y + 38, 12, 4, 0.10);
    } else {
        let f = (x.gate as f32 / x.gate_max.max(1) as f32).clamp(0.0, 1.0);
        d.fill(SOOT, gx - 1, GATE_Y - 1, gw + 2, GATE_H + 2, 0.08);
        d.fill(
            mix([0.25, 0.16, 0.08], [0.50, 0.35, 0.18], f),
            gx,
            GATE_Y,
            gw,
            GATE_H,
            0.09,
        );
        d.fill(SOOT, gx, GATE_Y + GATE_H / 2 - 1, gw, 2, 0.10);
        d.fill(SOOT, gx + gw / 2 - 1, GATE_Y, 2, GATE_H, 0.10);
    }
}

/// Машины осаждающих: таран у ворот, баллисты, катапульты и требюше в глубине; разбитые — обломки.
fn draw_engines(d: &mut Draw, t: &SimTables, x: &SiegeWorks) {
    let at = &t.army;
    let mut count: BTreeMap<&str, i32> = BTreeMap::new();
    let ys = [150, 420, 70, 500, 230, 350];
    for e in &x.engines {
        let id = at.def(e.unit).id.as_str();
        let n = count.entry(id).or_insert(0);
        let i = *n;
        *n += 1;
        let frac = (e.hp as f32 / e.max.max(1) as f32).clamp(0.0, 1.0);
        let (ex, ey) = match id {
            "battering ram" => (WALL_X - 86 - i * 70, GATE_Y + 14),
            "ballista" => (470, ys[(i as usize + 2) % ys.len()]),
            "trebuchet" => (330, ys[(i as usize + 1) % ys.len()]),
            _ => (410, ys[i as usize % ys.len()]),
        };
        if e.hp <= 0 {
            d.fill(SOOT, ex, ey + 10, 44, 16, 0.15);
            d.fill(WOOD_DARK, ex + 6, ey + 6, 30, 4, 0.16);
            continue;
        }
        match id {
            "battering ram" => {
                // крытый таран: навес и бревно с окованным концом
                d.fill(WOOD_DARK, ex, ey + 4, 70, 30, 0.15);
                d.fill(Color::srgb(0.55, 0.45, 0.30), ex + 4, ey, 62, 10, 0.16);
                d.fill(WOOD, ex + 10, ey + 16, 76, 8, 0.17);
                d.fill(Color::srgb(0.35, 0.35, 0.38), ex + 82, ey + 14, 8, 12, 0.17);
            }
            "trebuchet" => {
                d.fill(WOOD_DARK, ex, ey + 30, 50, 8, 0.15);
                d.fill(WOOD, ex + 20, ey, 8, 34, 0.16);
                d.slant(
                    WOOD,
                    ex as f32 + 24.0,
                    ey as f32 + 2.0,
                    54.0,
                    4.0,
                    0.55,
                    0.17,
                );
                d.fill(Color::srgb(0.35, 0.33, 0.30), ex + 2, ey + 6, 12, 12, 0.17);
            }
            "ballista" => {
                d.fill(WOOD_DARK, ex, ey + 14, 36, 8, 0.15);
                d.slant(
                    WOOD,
                    ex as f32 + 4.0,
                    ey as f32 + 10.0,
                    40.0,
                    3.0,
                    0.0,
                    0.16,
                );
                d.slant(
                    WOOD,
                    ex as f32 + 30.0,
                    ey as f32 + 2.0,
                    18.0,
                    3.0,
                    -1.2,
                    0.16,
                );
                d.slant(
                    WOOD,
                    ex as f32 + 30.0,
                    ey as f32 + 18.0,
                    18.0,
                    3.0,
                    1.2,
                    0.16,
                );
            }
            _ => {
                // катапульта: рама, рычаг с ковшом
                d.fill(WOOD_DARK, ex, ey + 20, 44, 10, 0.15);
                d.fill(WOOD, ex + 6, ey + 8, 6, 14, 0.16);
                d.slant(
                    WOOD,
                    ex as f32 + 8.0,
                    ey as f32 + 18.0,
                    40.0,
                    4.0,
                    0.7,
                    0.17,
                );
                d.fill(Color::srgb(0.35, 0.33, 0.30), ex + 34, ey - 10, 10, 8, 0.17);
            }
        }
        d.bar(ex, ey - 16, 44, frac);
    }
}

// ---------------------------------------------------------------------------------------------
// взятие власти на карте
// ---------------------------------------------------------------------------------------------

#[derive(Component)]
struct AuthorityMark;

fn authority_marks(
    mut commands: Commands,
    world: Option<Res<SimWorldRes>>,
    root: Option<Single<Entity, With<StratRoot>>>,
    marks: Query<Entity, With<AuthorityMark>>,
    mut last: Local<Vec<(ProvinceId, u64)>>,
) {
    let (Some(world), Some(root)) = (world, root) else {
        return;
    };
    let w = &world.0;
    let now: Vec<(ProvinceId, u64)> = w
        .provinces
        .iter()
        .filter(|p| p.mood.loyalists_ms > 0 && p.owner.is_some())
        .map(|p| (p.id, p.mood.loyalists_ms / 1000))
        .collect();
    if *last == now {
        return;
    }
    *last = now;
    for e in &marks {
        commands.entity(e).despawn();
    }
    let [r, g, b] = AUTHORITY_RGB;
    let purple = Color::srgb_u8(r, g, b);
    for &(p, secs) in last.iter() {
        let Some(camp) = w.army_map().camp_of(p) else {
            continue;
        };
        let s = strat_of(camp);
        let mark = commands
            .spawn((
                ChildOf(*root),
                AuthorityMark,
                Transform::from_translation(
                    (strat_local(s) + Vec2::new(0.0, 96.0))
                        .extend(Z_OBJECT + depth(s) * Z_DEPTH + 0.002),
                ),
                Visibility::Inherited,
            ))
            .id();
        commands.spawn((
            ChildOf(mark),
            Sprite::from_color(Color::BLACK, Vec2::new(26.0, 26.0)),
            Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
        ));
        commands.spawn((
            ChildOf(mark),
            Sprite::from_color(purple, Vec2::new(22.0, 22.0)),
            Transform::from_xyz(0.0, 0.0, 0.0001)
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
        ));
        commands.spawn((
            ChildOf(mark),
            BitmapText::new(mm_ss(secs * 1000), "mon_cor_14")
                .color(LIGHT)
                .align(Align::Center)
                .shadow(Color::BLACK)
                .width(80.0),
            Transform::from_xyz(-40.0, -18.0, 0.0002),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::army::Side;
    use crate::sim::siege::EngineHp;

    fn works() -> SiegeWorks {
        SiegeWorks {
            walls: WallLevel::Stone,
            segments: vec![1000; 6],
            segment_max: 1000,
            gate: 1000,
            gate_max: 1000,
            ..Default::default()
        }
    }

    #[test]
    fn works_line_tells_walls_gate_breach_and_attrition() {
        let mut w = works();
        assert_eq!(
            works_line(&w, 0),
            "Стены (каменная стена): 6/6 · ворота 100%"
        );
        w.segments[2] = 0;
        w.gate = 250;
        w.lost = [12, 3];
        w.engines.push(EngineHp {
            army: 1,
            slot: 0,
            unit: 0,
            hp: 500,
            max: 1000,
        });
        assert_eq!(
            works_line(&w, 2),
            "Стены (каменная стена): 5/6 · ворота 25% · ПРОЛОМ · машин 1, лестниц 2 · атрит −12 / −3"
        );
        w.gate = 0;
        assert!(works_line(&w, 0).contains("ворота выбиты"));
        let open = SiegeWorks::default();
        assert_eq!(works_line(&open, 0), "Стен нет");
    }

    #[test]
    fn segments_fill_the_wall_around_the_gate() {
        let r = segment_rects(6);
        assert_eq!(r.len(), 6);
        // три над воротами, три под ними, без наложений
        for (i, &(y, h)) in r.iter().enumerate() {
            assert!(h > 40);
            if i < 3 {
                assert!(y + h <= GATE_Y);
            } else {
                assert!(y >= GATE_Y + GATE_H);
                assert!(y + h <= 576);
            }
        }
        for p in r.windows(2) {
            assert!(p[0].0 + p[0].1 <= p[1].0);
        }
        assert_eq!(segment_rects(1).len(), 1);
        assert!(segment_rects(0).is_empty());
        assert_eq!(tower_ys(4).len(), 4);
        assert_eq!(tower_ys(99).len(), 6);
    }

    #[test]
    fn cursor_hits_gate_wall_and_breached_segment() {
        // виртуальные px: поле сдвинуто на FIELD.y
        let at = |x: i32, y: i32| Vec2::new((FIELD.x + x) as f32, (FIELD.y + y) as f32);
        assert_eq!(wall_hit(at(WALL_X + 10, GATE_Y + 20)), (true, false));
        assert_eq!(wall_hit(at(WALL_X + 10, 100)), (false, true));
        assert_eq!(wall_hit(at(WALL_X - 100, 100)), (false, false));
        let mut seg = vec![1000; 6];
        seg[0] = 0;
        let (y0, h0) = segment_rects(6)[0];
        let (y1, _) = segment_rects(6)[1];
        assert!(segment_down(&seg, at(WALL_X + 10, y0 + h0 / 2)));
        assert!(!segment_down(&seg, at(WALL_X + 10, y1 + 5)));
        assert!(!segment_down(&[], at(WALL_X + 10, y0 + 1)));
    }

    #[test]
    fn mm_ss_formats_game_time() {
        assert_eq!(mm_ss(0), "0:00");
        assert_eq!(mm_ss(61_500), "1:01");
        assert_eq!(mm_ss(30 * 60_000), "30:00");
    }

    #[test]
    fn defenders_stand_behind_the_wall() {
        use super::super::battle_view::start_pos;
        for k in [BattleKind::TownAssault, BattleKind::Siege] {
            let a = start_pos(k, Side::Attacker, 0);
            let d = start_pos(k, Side::Defender, 0);
            assert!(a.x < WALL_X as f32);
            assert!(d.x > (WALL_X + WALL_W) as f32);
        }
    }
}
