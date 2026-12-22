//! Курсоры (Q25): 15 курсоров репака (`Images/Cursors`: 14 `.ani` + `hand.bmp`) рисуются спрайтом
//! поверх всего — с тем же целым множителем, что и экран 1024×768 (чёткие при ×2, ×3; видны на кадрах
//! смоука), системный курсор над экраном прячется. Вне экрана (поля) — системный.
//!
//! * Разбор `.ani` — [`crate::data::ani`]; кадры шагают по `jifRate` (≈167 мс), горячая точка (0, 0).
//! * Состояние → курсор — чистые функции [`strat_cursor`], [`battle_cursor`], [`rclick_plan`]:
//!   загрузка — `wait`; перетаскивание карты — `hand.bmp` (открытая ладонь); над кнопками, табличками,
//!   местами двора, крестиками окон — `hand-anim`; над своей армией — `hand`; с выбранной своей армией
//!   ПКМ-цель: враждебная армия — `sword`, вражеский город — `siege` (приказ «Атака» — `assault`), деревня
//!   враждебной провинции — `plunder`, лагерь наёмников — `camp`, свой город — `deploy`, прочая земля —
//!   `hand-anim`; открыта аудиенция — `diplo` (провинции дара и требования выбираются щелчком по карте).
//!   Боевой вид: развёртывание — `deploy`; выбран свой отряд: враг под курсором — `sword`/`arrows`
//!   (стрелок), в штурме ворота — `assault`, стена — `ladders` (пролом — `climb`).
//! * ПКМ по карте берёт цель из того же [`rclick_plan`] (`army::army_input`): что показывает курсор,
//!   то и будет приказано.
//! * `?oscursor` в адресе (натив — `KOH_OSCURSOR=1`) — оставить системный курсор.

use bevy::asset::LoadState;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParam;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use bevy::window::{CursorOptions, PrimaryWindow};

use super::army::{Army, ArmyUi, SelectedArmy};
use super::assets::RawBytes;
use super::battle_view::{FIELD, Phase, Scene};
use super::front::Front;
use super::load::{GameData, Session};
use super::screen::ScreenFit;
use super::sim::{SimTablesRes, SimWorldRes};
use super::strat::StratWorld;
use super::ui::{HudButton, OpenWindows, UiPointer, UiWindow, WinKind};
use crate::data::ani::{AniCursor, CursorFrame, parse_ani, parse_bmp_keyed};
use crate::data::politmap::ProvinceId;
use crate::data::strat::ZoneSite;
use crate::sim::SimWorld;
use crate::sim::army::{ArmyId, BattleKind, CampId, MPX, Order, Side, Target};
use crate::sim::zones::ZoneKind;
use crate::view::strat::{castle_world, strat_to_world, world_to_strat};
use crate::data::screens::IRect;
use crate::view::{Place, screen_to_world, virtual_to_world};

/// Курсор поверх окон, меню и подсказок (камера видит z до 1000).
pub const Z_CURSOR: f32 = 900.0;

/// Курсоры репака. Порядок — порядок загрузки.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum CursorKind {
    /// `def.ani` — обычный (латная перчатка).
    #[default]
    Default,
    /// `hand.ani` — над своей армией (выбрать).
    Hand,
    /// `hand-anim.ani` — над кнопкой; ПКМ «идти сюда».
    HandAnim,
    /// `sword.ani` — атаковать армию / отряд.
    Sword,
    /// `arrows.ani` — стрелять (выбран стрелок).
    Arrows,
    /// `siege.ani` — осадить город.
    Siege,
    /// `assault.ani` — штурм города / ворот.
    Assault,
    /// `plunder.ani` — разграбить деревню.
    Plunder,
    /// `camp.ani` — к лагерю наёмников.
    Camp,
    /// `deploy.ani` — развёртывание в боевом виде; ввести армию в свой город.
    Deploy,
    /// `diplo.ani` — выбор провинции для аудиенции.
    Diplo,
    /// `ladders.ani` — на стену по лестницам.
    Ladders,
    /// `climb.ani` — через пролом.
    Climb,
    /// `wait.ani` — загрузка.
    Wait,
    /// `hand.bmp` — открытая ладонь: перетаскивание карты.
    Grab,
}

impl CursorKind {
    pub const ALL: [CursorKind; 15] = [
        CursorKind::Default,
        CursorKind::Hand,
        CursorKind::HandAnim,
        CursorKind::Sword,
        CursorKind::Arrows,
        CursorKind::Siege,
        CursorKind::Assault,
        CursorKind::Plunder,
        CursorKind::Camp,
        CursorKind::Deploy,
        CursorKind::Diplo,
        CursorKind::Ladders,
        CursorKind::Climb,
        CursorKind::Wait,
        CursorKind::Grab,
    ];

    /// Файл в `web/assets/cursors/`.
    pub fn file(self) -> &'static str {
        match self {
            CursorKind::Default => "def.ani",
            CursorKind::Hand => "hand.ani",
            CursorKind::HandAnim => "hand-anim.ani",
            CursorKind::Sword => "sword.ani",
            CursorKind::Arrows => "arrows.ani",
            CursorKind::Siege => "siege.ani",
            CursorKind::Assault => "assault.ani",
            CursorKind::Plunder => "plunder.ani",
            CursorKind::Camp => "camp.ani",
            CursorKind::Deploy => "deploy.ani",
            CursorKind::Diplo => "diplo.ani",
            CursorKind::Ladders => "ladders.ani",
            CursorKind::Climb => "climb.ani",
            CursorKind::Wait => "wait.ani",
            CursorKind::Grab => "hand.bmp",
        }
    }

    /// Имя для журнала и смоука (`koh.cursor` в консоли).
    pub fn name(self) -> &'static str {
        match self {
            CursorKind::Grab => "hand-bmp",
            k => k.file().split('.').next().unwrap_or_default(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// правила: что под курсором → какой курсор и какой приказ
// ---------------------------------------------------------------------------------------------

/// Что под курсором на стратегической карте относительно выбранной своей армии.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MapHover {
    /// Чужая армия и враждебна ли.
    pub army: Option<(ArmyId, bool)>,
    /// Своя армия (не выбранная) — выбрать ЛКМ.
    pub own_army: bool,
    pub camp: Option<CampId>,
    /// Деревня/ферма/… враждебной провинции: (провинция, номер зоны в `ProvinceState::zones`).
    pub zone: Option<(ProvinceId, u16)>,
    /// Курсор у замка провинции `prov`.
    pub town: bool,
    pub prov: Option<ProvinceId>,
    pub prov_hostile: bool,
    pub prov_own: bool,
    /// Точка под курсором, мировые px × `MPX`.
    pub at: [i64; 2],
}

/// ПКМ выбранной своей армией: приказ, цель и курсор. `pending` — приказ панели армии, ждущий цели.
pub fn rclick_plan(pending: Option<Order>, h: &MapHover) -> Option<(Order, Target, CursorKind)> {
    let hostile_army = h.army.filter(|a| a.1).map(|a| a.0);
    match pending {
        Some(Order::Siege) => h
            .prov
            .filter(|_| h.prov_hostile)
            .map(|p| (Order::Siege, Target::Siege(p), CursorKind::Siege)),
        Some(Order::Attack) => match (hostile_army, h.prov) {
            (Some(a), _) => Some((Order::Attack, Target::Army(a), CursorKind::Sword)),
            (None, Some(p)) if h.prov_hostile => {
                Some((Order::Attack, Target::Town(p), CursorKind::Assault))
            }
            _ => None,
        },
        _ => {
            if let Some(a) = hostile_army {
                return Some((Order::Attack, Target::Army(a), CursorKind::Sword));
            }
            if let Some(c) = h.camp {
                return Some((Order::March, Target::Camp(c), CursorKind::Camp));
            }
            let p = h.prov?;
            Some(if h.prov_hostile && h.town {
                (Order::Siege, Target::Siege(p), CursorKind::Siege)
            } else if let Some((zp, z)) = h.zone.filter(|_| h.prov_hostile) {
                (Order::March, Target::Zone(zp, z), CursorKind::Plunder)
            } else if h.prov_own && h.town {
                (Order::March, Target::Province(p), CursorKind::Deploy)
            } else {
                (Order::March, Target::Point(p, h.at), CursorKind::HandAnim)
            })
        }
    }
}

/// Стратегический / политический вид: всё, от чего зависит курсор.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StratState {
    pub loading: bool,
    pub dragging: bool,
    pub over_ui: bool,
    /// Над кнопкой, табличкой, местом двора, крестиком окна.
    pub over_clickable: bool,
    /// Аудиенция открыта (провинции выбираются щелчком по карте).
    pub diplo: bool,
    /// Выбрана своя армия (ПКМ — приказ); `plan` — что выйдет.
    pub own_selected: bool,
    pub plan: Option<CursorKind>,
    /// Над своей армией (выбрать ЛКМ).
    pub over_own_army: bool,
}

pub fn strat_cursor(s: &StratState) -> CursorKind {
    if s.loading {
        CursorKind::Wait
    } else if s.dragging {
        CursorKind::Grab
    } else if s.over_ui {
        if s.over_clickable {
            CursorKind::HandAnim
        } else {
            CursorKind::Default
        }
    } else if s.diplo {
        CursorKind::Diplo
    } else if s.over_own_army {
        CursorKind::Hand
    } else if s.own_selected {
        s.plan.unwrap_or(CursorKind::Default)
    } else {
        CursorKind::Default
    }
}

/// Боевой вид (Q16/Q17): поле и выбранный свой отряд.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BattleState {
    pub in_field: bool,
    pub over_clickable: bool,
    pub deploy: bool,
    pub own_selected: bool,
    /// Враг под курсором; выбран ли стрелок.
    pub over_enemy: bool,
    pub ranged: bool,
    /// Штурм (стена на поле) и что под курсором.
    pub on_gate: bool,
    pub on_wall: bool,
    /// Участок стены под курсором разрушен.
    pub breached: bool,
}

pub fn battle_cursor(b: &BattleState) -> CursorKind {
    if !b.in_field {
        return if b.over_clickable {
            CursorKind::HandAnim
        } else {
            CursorKind::Default
        };
    }
    if b.deploy {
        return CursorKind::Deploy;
    }
    if !b.own_selected {
        return CursorKind::Default;
    }
    if b.over_enemy {
        return if b.ranged {
            CursorKind::Arrows
        } else {
            CursorKind::Sword
        };
    }
    if b.on_gate {
        CursorKind::Assault
    } else if b.on_wall {
        if b.breached {
            CursorKind::Climb
        } else {
            CursorKind::Ladders
        }
    } else {
        CursorKind::Default
    }
}

// ---------------------------------------------------------------------------------------------
// цели на карте: зоны, замки, фигуры
// ---------------------------------------------------------------------------------------------

/// Зона на карте: точка (страт-px), провинция и номер в `ProvinceState::zones`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneTarget {
    pub at: Vec2,
    /// Номер в `StratDefs::zone_list`.
    pub site: usize,
    pub province: ProvinceId,
    pub index: u16,
}

/// Место `zones.ini` → провинция и номер зоны ядра: `zones::start_zones` перечисляет места провинции по
/// типам [`ZoneKind::ALL`], внутри типа — в порядке файла.
pub fn site_index(sites: &[ZoneSite]) -> Vec<(ProvinceId, u16)> {
    let kind = |z: &ZoneSite| {
        let k = ZoneKind::from_key(z.0.split("_zone").next().unwrap_or_default());
        ZoneKind::ALL.iter().position(|x| Some(*x) == k).unwrap_or(0)
    };
    let mut order: Vec<usize> = (0..sites.len()).collect();
    order.sort_by_key(|&i| (sites[i].3, kind(&sites[i]), i));
    let mut out = vec![(0, 0); sites.len()];
    let (mut last, mut n) = (0, 0);
    for i in order {
        let p = sites[i].3;
        n = if p == last { n + 1 } else { 0 };
        last = p;
        out[i] = (p, n);
    }
    out
}

pub fn zone_targets(sites: &[ZoneSite], w: &SimWorld) -> Vec<ZoneTarget> {
    site_index(sites)
        .into_iter()
        .enumerate()
        .filter(|(_, (p, i))| {
            w.province(*p)
                .is_some_and(|ps| (*i as usize) < ps.zones.len())
        })
        .map(|(site, (province, index))| ZoneTarget {
            at: world_to_strat(Vec2::new(sites[site].1 as f32, sites[site].2 as f32)),
            site,
            province,
            index,
        })
        .collect()
}

#[derive(Resource, Default)]
pub struct ZoneTargets(pub Vec<ZoneTarget>);

/// Радиусы попадания (страт-px): фигура армии (как `army::army_input`), замок, зона.
const FIG_RADIUS: f32 = 30.0;
const TOWN_RADIUS: f32 = 44.0;
pub const ZONE_RADIUS: f32 = 30.0;

/// Фигура: id, лагерь ли, позиция (страт-px).
pub type Fig = (ArmyId, bool, Vec2);

/// Что под точкой `s` (страт-px) для армии `me`.
pub fn map_hover(
    s: Vec2,
    me: ArmyId,
    w: &SimWorld,
    strat: &StratWorld,
    data: &GameData,
    figs: &[Fig],
    zones: &[ZoneTarget],
) -> MapHover {
    let mut h = MapHover::default();
    let Some(mine) = w.armies.get(me) else {
        return h;
    };
    if let Some(&(id, camp, _)) = figs
        .iter()
        .filter(|f| f.0 != me || f.1)
        .filter(|f| (f.2 - Vec2::new(0.0, 18.0) - s).length() < FIG_RADIUS)
        .min_by(|a, b| (a.2 - s).length().total_cmp(&(b.2 - s).length()))
    {
        if camp {
            h.camp = Some(id);
        } else if let Some(other) = w.armies.get(id) {
            if other.owner.is_some() && other.owner == mine.owner {
                h.own_army = true;
            } else {
                h.army = Some((id, w.hostile(mine, other)));
            }
        }
    }
    let Some(p) = strat.province_at(s) else {
        return h;
    };
    h.prov = Some(p);
    let at = strat_to_world(s);
    h.at = [(at.x * MPX as f32) as i64, (at.y * MPX as f32) as i64];
    let owner = w.province(p).and_then(|x| x.owner);
    h.prov_own = owner.is_some() && owner == mine.owner;
    h.prov_hostile = w.hostile_province(mine.owner, mine.rebel, p);
    h.town = data
        .world
        .province(p)
        .is_some_and(|pr| (world_to_strat(castle_world(pr.castle_pt)) - s).length() < TOWN_RADIUS);
    if h.prov_hostile {
        h.zone = zones
            .iter()
            .filter(|z| z.province == p && (z.at - s).length() < ZONE_RADIUS)
            .min_by(|a, b| (a.at - s).length().total_cmp(&(b.at - s).length()))
            .map(|z| (z.province, z.index));
    }
    h
}

// ---------------------------------------------------------------------------------------------
// Bevy
// ---------------------------------------------------------------------------------------------

pub struct CursorPlugin;

impl Plugin for CursorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CursorState>()
            .init_resource::<ZoneTargets>()
            .add_systems(Startup, start_loading)
            .add_systems(Update, super::screen::hd_samplers)
            .add_systems(
                Update,
                (
                    finish_loading,
                    build_zone_targets,
                    resolve_cursor,
                    draw_cursor,
                )
                    .chain()
                    .after(super::map::hover_province),
            );
    }
}

/// Какой курсор сейчас (для смоука — `koh.cursor=<имя>` в консоли при смене).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CursorState {
    pub kind: CursorKind,
}

#[derive(Resource)]
struct CursorPending(Vec<Handle<RawBytes>>);

struct CursorAnim {
    ani: AniCursor,
    frames: Vec<Handle<Image>>,
}

#[derive(Resource)]
struct CursorArt(Vec<CursorAnim>);

#[derive(Component)]
struct CursorSprite;

/// Системный курсор вместо спрайта: `?oscursor` / `KOH_OSCURSOR=1`.
pub fn os_cursor() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.location().search().ok())
            .is_some_and(|q| {
                q.trim_start_matches('?')
                    .split('&')
                    .any(|p| p == "oscursor")
            })
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::var_os("KOH_OSCURSOR").is_some_and(|v| v != "0")
    }
}

fn start_loading(mut commands: Commands, assets: Res<AssetServer>) {
    let handles = CursorKind::ALL
        .iter()
        .map(|k| assets.load(format!("cursors/{}", k.file())))
        .collect();
    commands.insert_resource(CursorPending(handles));
}

fn frame_image(f: &CursorFrame) -> Image {
    let mut img = Image::new(
        Extent3d {
            width: f.width,
            height: f.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        f.rgba.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    // курсор масштабируется целым множителем экрана — без сглаживания
    img.sampler = ImageSampler::nearest();
    img
}

fn finish_loading(
    mut commands: Commands,
    pending: Option<Res<CursorPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(pending) = pending else { return };
    if pending
        .0
        .iter()
        .any(|h| matches!(assets.get_load_state(h), Some(LoadState::Failed(_))))
    {
        warn!("курсоры не загрузились — остаётся системный");
        commands.remove_resource::<CursorPending>();
        return;
    }
    let Some(bytes) = pending
        .0
        .iter()
        .map(|h| raw.get(h).map(|r| r.0.as_slice()))
        .collect::<Option<Vec<&[u8]>>>()
    else {
        return;
    };
    commands.remove_resource::<CursorPending>();
    let mut art = Vec::new();
    for (k, b) in CursorKind::ALL.iter().zip(bytes) {
        let ani = if k.file().ends_with(".bmp") {
            parse_bmp_keyed(b, [128, 128, 128]).map(AniCursor::still)
        } else {
            parse_ani(b)
        };
        let ani = match ani {
            Ok(a) => a,
            Err(e) => {
                warn!("курсор {}: {e} — остаётся системный", k.file());
                return;
            }
        };
        let frames = ani
            .frames
            .iter()
            .map(|f| images.add(frame_image(f)))
            .collect();
        art.push(CursorAnim { ani, frames });
    }
    info!(
        "курсоры: {} (кадров {})",
        art.len(),
        art.iter().map(|a| a.frames.len()).sum::<usize>()
    );
    commands.insert_resource(CursorArt(art));
    commands.spawn((
        CursorSprite,
        Sprite::default(),
        Anchor::TOP_LEFT,
        Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z_CURSOR)),
        Visibility::Hidden,
    ));
}

fn build_zone_targets(
    world: Option<Res<SimWorldRes>>,
    strat: Option<Res<StratWorld>>,
    mut zones: ResMut<ZoneTargets>,
    mut built: Local<bool>,
) {
    let (Some(world), Some(strat)) = (world, strat) else {
        *built = false;
        return;
    };
    // зоны ядра не меняют состава после старта; новая партия — новый `SimWorldRes`
    if *built && !world.is_added() && !strat.is_added() {
        return;
    }
    zones.0 = zone_targets(&strat.defs.zone_list, &world.0);
    *built = true;
}

/// Всё, что читает выбор курсора.
#[derive(SystemParam)]
pub struct CursorCtx<'w, 's> {
    pointer: Res<'w, UiPointer>,
    buttons: Res<'w, ButtonInput<MouseButton>>,
    data: Option<Res<'w, GameData>>,
    session: Option<Res<'w, Session>>,
    world: Option<Res<'w, SimWorldRes>>,
    tables: Option<Res<'w, SimTablesRes>>,
    strat: Option<Res<'w, StratWorld>>,
    scene: Option<Res<'w, Scene>>,
    front: Option<Res<'w, Front>>,
    selected: Res<'w, SelectedArmy>,
    army_ui: Res<'w, ArmyUi>,
    open: Res<'w, OpenWindows>,
    cam: Res<'w, super::map::MapCam>,
    zones: Res<'w, ZoneTargets>,
    tip: Res<'w, super::tablets::HudHotspots>,
    figs: Query<'w, 's, &'static Army>,
    hud_buttons: Query<'w, 's, &'static HudButton>,
    wins: Query<'w, 's, &'static UiWindow>,
}

/// Места двора: 9 × 60 px от левого края полоски `court::BAR` (правее — табличка сокровищницы).
fn over_court_slot(v: Vec2) -> bool {
    let bar = super::noble_menu::BAR;
    let slots = crate::data::screens::IRect::new(
        bar.x,
        bar.y,
        crate::sim::court::COURT_SLOTS as i32 * 60,
        bar.h,
    );
    slots.contains(v.x, v.y)
}

/// Кнопки, таблички, места двора, крестики открытых окон.
fn over_clickable(c: &CursorCtx) -> bool {
    let at = |p: Place, r: IRect| c.pointer.at(p).is_some_and(|v| r.contains(v.x, v.y));
    let battle = c.scene.as_ref().is_some_and(|s| s.battle.is_some());
    (!battle && c.hud_buttons.iter().any(|b| at(Place::BottomLeft, b.rect)))
        || (!battle && c.tip.over(&c.pointer))
        || (!battle
            && c.pointer.at(Place::Top).is_some_and(over_court_slot)
            && !c
                .wins
                .iter()
                .any(|w| c.open.is_open(w.kind) && c.pointer.on(w)))
        || c.wins
            .iter()
            .any(|w| c.open.is_open(w.kind) && w.close.is_some_and(|r| at(w.kind.place(), r)))
}

fn battle_state(c: &CursorCtx, v: Vec2) -> Option<BattleState> {
    let scene = c.scene.as_ref()?;
    let bid = scene.battle?;
    let (Some(world), Some(tables)) = (c.world.as_ref(), c.tables.as_ref()) else {
        return Some(BattleState::default());
    };
    let w = &world.0;
    let mut b = BattleState {
        in_field: FIELD.contains(v.x, v.y)
            && !c
                .wins
                .iter()
                .any(|x| c.open.is_open(x.kind) && x.rect.contains(v.x, v.y)),
        deploy: scene.phase == Phase::Deploy,
        ..default()
    };
    let me = super::battle_view::side_of_player(w, bid);
    let fight = w.combat.fights.get(&bid);
    let fighter = |i: usize| fight.and_then(|f| f.fighters.get(i));
    if let Some(sel) = scene.selected
        && let Some(f) = fighter(sel)
        && Some(f.side) == me
    {
        b.own_selected = true;
        b.ranged = tables.0.battle.unit(f.unit).ranged;
    }
    if let Some(rt) = w.rt_battle(bid) {
        // realtime-бой (Q28): отряд под курсором знает поле, стена — по карте
        b.over_enemy = scene
            .hover
            .and_then(|i| rt.squads.get(i))
            .is_some_and(|s| me.is_some_and(|m| s.side != m) && s.targetable());
        if let Some((gate, down)) = super::battle_rt_view::wall_under(rt, scene.cam, v)
            .filter(|_| b.in_field && me == Some(Side::Attacker))
        {
            b.on_gate = gate;
            b.on_wall = !gate;
            b.breached = !gate && down;
        }
        return Some(b);
    }
    b.over_enemy = (0..scene.figs.len()).any(|i| {
        (scene.figs[i].pos - v).length() < FIG_RADIUS
            && fighter(i).is_some_and(|f| me.is_some_and(|m| f.side != m) && f.men > 0)
    });
    let siege = w
        .armies
        .battles
        .get(&bid)
        .is_some_and(|x| matches!(x.kind, BattleKind::TownAssault | BattleKind::Siege));
    if siege && me == Some(Side::Attacker) {
        let (gate, wall) = super::siege_ui::wall_hit(v);
        b.on_gate = gate;
        b.on_wall = wall;
        b.breached = wall
            && w.siege_works(bid)
                .is_some_and(|s| super::siege_ui::segment_down(&s.segments, v));
    }
    Some(b)
}

fn strat_state(c: &CursorCtx, v: Vec2, dragging: bool) -> StratState {
    let loading = c.data.is_none() || c.world.is_none();
    let mut s = StratState {
        loading,
        dragging,
        over_ui: c.pointer.over_ui,
        over_clickable: c.pointer.over_ui && over_clickable(c),
        diplo: c.open.is_open(WinKind::Diplomacy),
        ..default()
    };
    let (Some(world), Some(data), Some(strat), Some(session)) = (
        c.world.as_ref(),
        c.data.as_ref(),
        c.strat.as_ref(),
        c.session.as_ref(),
    ) else {
        return s;
    };
    if session.political || s.over_ui {
        return s;
    }
    let w = &world.0;
    let m = c.cam.0.virtual_to_map(v);
    let figs: Vec<Fig> = c.figs.iter().map(|a| (a.id, a.camp, a.pos)).collect();
    s.over_own_army = c
        .figs
        .iter()
        .filter(|a| !a.camp && Some(a.id) != c.selected.0)
        .filter(|a| (a.pos - Vec2::new(0.0, 18.0) - m).length() < FIG_RADIUS)
        .any(|a| {
            w.armies
                .get(a.id)
                .is_some_and(|x| x.owner.is_some() && x.owner == w.player)
        });
    if let Some(id) = c.selected.0
        && w.armies
            .get(id)
            .is_some_and(|a| a.owner.is_some() && a.owner == w.player)
    {
        s.own_selected = true;
        let h = map_hover(m, id, w, strat, data, &figs, &c.zones.0);
        s.plan = rclick_plan(c.army_ui.pending, &h).map(|p| p.2);
    }
    s
}

fn resolve_cursor(
    c: CursorCtx,
    mut state: ResMut<CursorState>,
    mut press: Local<Option<(Vec2, bool)>>,
) {
    let Some(v) = c.pointer.screen else { return };
    // перетаскивание карты: нажата кнопка над картой и мышь ушла дальше 4 px
    let drag_buttons = [MouseButton::Left, MouseButton::Middle, MouseButton::Right];
    if c.buttons.any_just_pressed(drag_buttons) {
        *press = (!c.pointer.over_ui).then_some((v, false));
    }
    if !c.buttons.any_pressed(drag_buttons) {
        *press = None;
    }
    if let Some((start, moved)) = press.as_mut() {
        *moved |= (v - *start).length() > 4.0;
    }
    let dragging = press.is_some_and(|p| p.1)
        && c.scene.as_ref().is_none_or(|s| s.battle.is_none())
        // ПКМ с выбранной армией — приказ, не сдвиг
        && !(c.buttons.pressed(MouseButton::Right) && c.selected.0.is_some());
    let kind = if c.front.as_ref().is_some_and(|f| f.visible()) {
        if c.data.is_none() {
            CursorKind::Wait
        } else {
            CursorKind::Default
        }
    } else if let Some(b) = battle_state(&c, c.pointer.raw(Place::Center).unwrap_or(v)) {
        battle_cursor(&BattleState {
            over_clickable: over_clickable(&c),
            ..b
        })
    } else {
        strat_cursor(&strat_state(&c, v, dragging))
    };
    if state.kind != kind {
        state.kind = kind;
        info!("koh.cursor={}", kind.name());
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cursor(
    time: Res<Time<Real>>,
    art: Option<Res<CursorArt>>,
    state: Res<CursorState>,
    pointer: Res<UiPointer>,
    fit: Res<ScreenFit>,
    mut sprite: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<CursorSprite>>,
    mut options: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut since: Local<(CursorKind, f64)>,
    mut os: Local<Option<bool>>,
) {
    let os = *os.get_or_insert_with(os_cursor);
    let Some(art) = art else { return };
    let Ok((mut s, mut t, mut vis)) = sprite.single_mut() else {
        return;
    };
    let now = time.elapsed_secs_f64();
    if since.0 != state.kind {
        *since = (state.kind, now);
    }
    let show = !os && pointer.screen.is_some();
    if let Ok(mut o) = options.single_mut()
        && o.visible == show
    {
        o.visible = !show;
    }
    let Some(v) = pointer.screen.filter(|_| show) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let a = &art.0[CursorKind::ALL
        .iter()
        .position(|k| *k == state.kind)
        .unwrap_or(0)];
    let frame = a.ani.frame_at(((now - since.1) * 1000.0) as u64);
    let img = &a.frames[frame.min(a.frames.len() - 1)];
    if s.image != *img {
        s.image = img.clone();
    }
    // горячая точка (0, 0) у всех курсоров репака; позиция — по физическим пикселям (чётко при ×k)
    let hot = a.ani.frames[frame].hotspot;
    let k = fit.0.scale.max(1.0);
    let at = ((v - Vec2::new(hot.0 as f32, hot.1 as f32)) * k).floor() / k;
    t.translation = screen_to_world(at, fit.0.screen).extend(Z_CURSOR);
    vis.set_if_neq(Visibility::Inherited);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hostile_land(town: bool, zone: Option<(ProvinceId, u16)>) -> MapHover {
        MapHover {
            prov: Some(7),
            prov_hostile: true,
            town,
            zone,
            ..default()
        }
    }

    #[test]
    fn rclick_default_order_by_target() {
        // враждебная армия — атака, даже над чужой землёй
        let h = MapHover {
            army: Some((42, true)),
            ..hostile_land(true, None)
        };
        assert_eq!(
            rclick_plan(None, &h),
            Some((Order::Attack, Target::Army(42), CursorKind::Sword))
        );
        // мирная чужая армия — не цель: идём в провинцию
        let h = MapHover {
            army: Some((42, false)),
            prov: Some(3),
            at: [7000, 9000],
            ..default()
        };
        assert_eq!(
            rclick_plan(None, &h),
            Some((
                Order::March,
                Target::Point(3, [7000, 9000]),
                CursorKind::HandAnim
            ))
        );
        // вражеский замок — осада, деревня — грабёж, земля — поход
        assert_eq!(
            rclick_plan(None, &hostile_land(true, None)).map(|p| (p.1, p.2)),
            Some((Target::Siege(7), CursorKind::Siege))
        );
        assert_eq!(
            rclick_plan(Some(Order::March), &hostile_land(false, Some((7, 2)))).map(|p| (p.1, p.2)),
            Some((Target::Zone(7, 2), CursorKind::Plunder))
        );
        assert_eq!(
            rclick_plan(None, &hostile_land(false, None)).map(|p| p.2),
            Some(CursorKind::HandAnim)
        );
        // свой замок — ввести армию; лагерь наёмников
        let own = MapHover {
            prov: Some(5),
            prov_own: true,
            town: true,
            ..default()
        };
        assert_eq!(
            rclick_plan(None, &own).map(|p| p.2),
            Some(CursorKind::Deploy)
        );
        let camp = MapHover {
            camp: Some(9),
            ..own
        };
        assert_eq!(
            rclick_plan(None, &camp),
            Some((Order::March, Target::Camp(9), CursorKind::Camp))
        );
        // моря/ничего — нет цели
        assert_eq!(rclick_plan(None, &MapHover::default()), None);
    }

    #[test]
    fn rclick_pending_orders() {
        assert_eq!(
            rclick_plan(Some(Order::Attack), &hostile_land(false, None)),
            Some((Order::Attack, Target::Town(7), CursorKind::Assault))
        );
        assert_eq!(
            rclick_plan(Some(Order::Siege), &hostile_land(false, None)),
            Some((Order::Siege, Target::Siege(7), CursorKind::Siege))
        );
        // осада и штурм — только враждебной провинции
        let peace = MapHover {
            prov: Some(7),
            ..default()
        };
        assert_eq!(rclick_plan(Some(Order::Siege), &peace), None);
        assert_eq!(rclick_plan(Some(Order::Attack), &peace), None);
    }

    #[test]
    fn strat_cursor_priorities() {
        let base = StratState::default();
        assert_eq!(strat_cursor(&base), CursorKind::Default);
        assert_eq!(
            strat_cursor(&StratState {
                loading: true,
                dragging: true,
                ..base
            }),
            CursorKind::Wait
        );
        assert_eq!(
            strat_cursor(&StratState {
                dragging: true,
                ..base
            }),
            CursorKind::Grab
        );
        let ui = StratState {
            over_ui: true,
            own_selected: true,
            plan: Some(CursorKind::Sword),
            ..base
        };
        assert_eq!(strat_cursor(&ui), CursorKind::Default);
        assert_eq!(
            strat_cursor(&StratState {
                over_clickable: true,
                ..ui
            }),
            CursorKind::HandAnim
        );
        let map = StratState {
            over_ui: false,
            ..ui
        };
        assert_eq!(strat_cursor(&map), CursorKind::Sword);
        assert_eq!(
            strat_cursor(&StratState {
                over_own_army: true,
                ..map
            }),
            CursorKind::Hand
        );
        assert_eq!(
            strat_cursor(&StratState { diplo: true, ..map }),
            CursorKind::Diplo
        );
    }

    #[test]
    fn battle_cursor_rules() {
        let b = BattleState {
            in_field: true,
            own_selected: true,
            ..default()
        };
        assert_eq!(battle_cursor(&b), CursorKind::Default);
        assert_eq!(
            battle_cursor(&BattleState { deploy: true, ..b }),
            CursorKind::Deploy
        );
        assert_eq!(
            battle_cursor(&BattleState {
                over_enemy: true,
                ..b
            }),
            CursorKind::Sword
        );
        assert_eq!(
            battle_cursor(&BattleState {
                over_enemy: true,
                ranged: true,
                ..b
            }),
            CursorKind::Arrows
        );
        assert_eq!(
            battle_cursor(&BattleState { on_gate: true, ..b }),
            CursorKind::Assault
        );
        assert_eq!(
            battle_cursor(&BattleState { on_wall: true, ..b }),
            CursorKind::Ladders
        );
        assert_eq!(
            battle_cursor(&BattleState {
                on_wall: true,
                breached: true,
                ..b
            }),
            CursorKind::Climb
        );
        // чужой отряд выбран — команд нет
        assert_eq!(
            battle_cursor(&BattleState {
                own_selected: false,
                over_enemy: true,
                ..b
            }),
            CursorKind::Default
        );
        assert_eq!(
            battle_cursor(&BattleState {
                in_field: false,
                over_clickable: true,
                ..b
            }),
            CursorKind::HandAnim
        );
    }

    #[test]
    fn cursor_files_are_the_repack_set() {
        let files: std::collections::BTreeSet<_> =
            CursorKind::ALL.iter().map(|k| k.file()).collect();
        assert_eq!(files.len(), 15);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/assets/cursors");
        for f in &files {
            assert!(dir.join(f).exists(), "{f}");
        }
        assert_eq!(CursorKind::HandAnim.name(), "hand-anim");
        assert_eq!(CursorKind::Grab.name(), "hand-bmp");
    }
}
