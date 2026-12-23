//! Армии на стратегической карте (Q14): фигуры армий ядра (`crate::sim::army*`) и ввод.
//!
//! Фигура армии — лист `Images/Units/Army/army_walk|idle` (8 сторон из 16, 73 × 73 px), перекрашенный
//! по карте веса W в рампу `color1` государства; знамя — `Images/Flags/World` (поле `color1`,
//! фигура `ornament` в `color2`). За маршалом — уменьшенные фигурки по числу отрядов (до 9, строем по
//! три позади, по направлению похода). Лагеря наёмников — серые фигуры без знамени. Армия в море —
//! корабль ([`super::ship`], Q30).
//!
//! Позиция — из ядра (мировые px × 1000 → страт-px), между шагами ядра (100 игровых мс) фигура
//! догоняет её плавно. Направление — `heading` ядра.
//!
//! Ввод: Tab — следующая своя армия (выбрать и показать); ЛКМ по фигуре — выбрать (панель армии, [`WinKind::Army`]), ЛКМ мимо — снять выбор;
//! ПКМ по карте своей выбранной армией — поход в эту точку, ПКМ по чужой армии — атака; после приказа
//! «Атака» / «Осада» / «Поход» с панели или цифрового блока ПКМ задаёт цель этого приказа.
//! Цифровой блок (7 поход, 8 стоп, 9 лагерь, 4 укрепиться, 5 атака, 6 осада, 1 на корабль,
//! 2 высадка, 3 строить корабль) работает, пока выбрана своя армия на стратегическом виде: нажатия
//! снимаются до `ui::hotkeys`, фильтры политкарты в это время не включаются. Буквенные клавиши
//! оригинала (W T C F A I O N U) заняты прокруткой карты и окнами ремейка — только кнопки панели.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;

use super::load::{GameData, Session};
use super::map::{ClickTaken, MapCam};
use super::ship::{self, ShipArt};
use super::sim::{SimTablesRes, SimWorldRes};
use super::strat::{
    FLAG_FPS, FrameAnim, KingdomArt, StratRoot, StratWorld, Z_DEPTH, Z_OBJECT, anchor, sprite_image,
};
use super::ui::{OpenWindows, UiPointer, WinKind};
use crate::sim::army::{ArmyId, MPX, Order};
use crate::sim::army_world::ArmyError;
use crate::view::raster::{Rgba, recolor};
use crate::view::strat::{depth, dir8, strat_local, world_to_strat};

/// Кадров в секунду: ходьба (14 кадров) и стоянка (7).
const WALK_FPS: f32 = 14.0;
const IDLE_FPS: f32 = 7.0;
/// Радиус «попадания» по армии, страт-px.
const PICK_RADIUS: f32 = 30.0;
const CLICK_SLOP: f32 = 4.0;
/// Масштаб фигурок отрядов.
const SQUAD_SCALE: f32 = 0.6;
/// Дальше этого (страт-px) фигура не догоняет, а прыгает (загрузка, высадка).
const SNAP: f32 = 400.0;
/// Рампа лагерей наёмников и мятежников (серая).
const NEUTRAL_COLOR: u8 = 0;

/// Знамя над всадником, чуть сзади; на корабле — над кормой.
const BANNER_AT: Vec3 = Vec3::new(10.0, 14.0, -0.00001);
const SHIP_BANNER_AT: Vec3 = Vec3::new(16.0, 24.0, -0.00001);

/// Фигура армии ядра (или лагеря наёмников — `camp`).
#[derive(Component)]
pub struct Army {
    pub id: ArmyId,
    pub camp: bool,
    pub kingdom: Option<usize>,
    /// Где фигура сейчас (страт-px) — догоняет позицию ядра.
    pub pos: Vec2,
    pub dir: u8,
    pub squads: usize,
    /// Нарисована кораблём (Q30).
    pub ship: bool,
}

/// Знамя над фигурой.
#[derive(Component)]
pub struct ArmyBanner;

/// Фигурка отряда за маршалом.
#[derive(Component)]
pub struct SquadFig(usize);

/// Стрелка пути выбранной армии или метка его цели.
#[derive(Component)]
pub struct PathDot;

/// Кольцо под выбранной армией.
#[derive(Component)]
pub struct SelectRing;

/// Выбранная армия (id ядра).
#[derive(Resource, Default)]
pub struct SelectedArmy(pub Option<ArmyId>);

/// Состояние панели армии: приказ, ждущий цели, выбранный отряд, строка итога.
#[derive(Resource, Default, Debug)]
pub struct ArmyUi {
    pub pending: Option<Order>,
    /// Выбранный слот: (машина?, номер).
    pub squad: Option<(bool, usize)>,
}

/// Позиция ядра (мировые px × 1000) → страт-px.
pub fn strat_of(pos: [i64; 2]) -> Vec2 {
    world_to_strat(Vec2::new(
        pos[0] as f32 / MPX as f32,
        pos[1] as f32 / MPX as f32,
    ))
}

/// Направление `heading` ядра (мировые оси) → одна из 8 сторон листа.
fn heading_dir(h: [i64; 2]) -> Option<u8> {
    let v = world_to_strat(Vec2::new(h[0] as f32, h[1] as f32));
    (v.length_squared() > 0.0).then(|| dir8(v))
}

fn army_image(
    images: &mut Assets<Image>,
    sheets: &(Rgba, Rgba),
    ramps: &[Vec<[u8; 3]>],
    color: u8,
) -> Handle<Image> {
    let recolored = recolor(&sheets.0, &sheets.1, &ramps[color as usize % ramps.len()]);
    images.add(sprite_image(recolored))
}

/// Текст ошибки приказа / найма.
pub fn err_text(e: &ArmyError) -> String {
    match e {
        ArmyError::NoArmy => "Армии нет.".into(),
        ArmyError::NoProvince => "Нет такой провинции.".into(),
        ArmyError::NotMarshal => "Нужен маршал.".into(),
        ArmyError::MarshalBusy => "Маршал уже ведёт армию.".into(),
        ArmyError::NotOwner => "Это не наша провинция.".into(),
        ArmyError::ArmyFull => "В армии нет места (9 отрядов).".into(),
        ArmyError::EnginesFull => "Машин уже 4.".into(),
        ArmyError::GarrisonFull => "Гарнизон полон (6 отрядов).".into(),
        ArmyError::EnginesNeedArmy => "Машины — только в армию.".into(),
        ArmyError::Blocked(_) => "Нельзя нанять: не выполнены требования.".into(),
        ArmyError::NoGold { need } => format!("Нужно золота: {need}."),
        ArmyError::NoFood { need } => format!("Нужно еды на складе города: {need}."),
        ArmyError::NoPeople => "В провинции нет людей.".into(),
        ArmyError::NotHere => "Армия должна стоять в этом городе.".into(),
        ArmyError::Busy => "Армия занята.".into(),
        ArmyError::InBattle => "Армия в бою.".into(),
        ArmyError::NoPath => "Туда нет пути по суше.".into(),
        ArmyError::NoPassage => "Чужая земля: проход только на войне.".into(),
        ArmyError::NeedTactics => "Укрепиться: нужен навык «Тактика».".into(),
        ArmyError::NeedAdmiral => "Строить корабли: нужен навык «Адмирал».".into(),
        ArmyError::NeedCamp => "Строить корабли: сперва разбейте лагерь у воды.".into(),
        ArmyError::NoWater => "Строить корабли: вода слишком далеко, разбейте лагерь ближе к берегу.".into(),
        ArmyError::NeedPort => "Сесть на корабль: нужны гавань или прибрежная деревня.".into(),
        ArmyError::NotCoastal => "Провинция не у моря.".into(),
        ArmyError::AtSea => "Армия в море.".into(),
        ArmyError::NotAtSea => "Армия не в море.".into(),
        ArmyError::NotHostile => "Это не враг.".into(),
        ArmyError::NoSquad => "Нет такого отряда.".into(),
        ArmyError::NothingToDo => "Укажите цель (ПКМ по карте).".into(),
        ArmyError::NoBattle => "Боя нет.".into(),
    }
}

/// Приказ без цели — сразу; с целью — ждёт ПКМ.
pub fn give_order(
    w: &mut crate::sim::SimWorld,
    t: &crate::sim::SimTables,
    id: ArmyId,
    o: Order,
    ui: &mut ArmyUi,
) {
    if matches!(o, Order::March | Order::Attack | Order::Siege) {
        ui.pending = Some(o);
        return;
    }
    ui.pending = None;
    if let Err(e) = w.order_army(t, id, o, None) {
        info!("приказ {o:?}: {}", err_text(&e));
    }
}

/// Цифровой блок — приказы выбранной своей армии (нажатия снимаются до `ui::hotkeys`).
pub fn army_keys(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    session: Option<Res<Session>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    selected: Res<SelectedArmy>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut ui: ResMut<ArmyUi>,
) {
    let (Some(session), Some(tables), Some(mut world), Some(id)) =
        (session, tables, world, selected.0)
    else {
        return;
    };
    // приказы цифрового блока под боевой сценой не работают (Q16)
    if scene.is_some_and(|s| s.battle.is_some()) {
        return;
    }
    let w = world.bypass_change_detection();
    if session.political
        || w.armies
            .get(id)
            .is_none_or(|a| a.owner.is_none() || a.owner != w.player)
    {
        return;
    }
    const PAD: [(KeyCode, u8); 9] = [
        (KeyCode::Numpad1, 1),
        (KeyCode::Numpad2, 2),
        (KeyCode::Numpad3, 3),
        (KeyCode::Numpad4, 4),
        (KeyCode::Numpad5, 5),
        (KeyCode::Numpad6, 6),
        (KeyCode::Numpad7, 7),
        (KeyCode::Numpad8, 8),
        (KeyCode::Numpad9, 9),
    ];
    for (key, n) in PAD {
        if keys.just_pressed(key) {
            keys.clear_just_pressed(key);
            if let Some(o) = Order::from_numpad(n) {
                give_order(&mut world, &tables, id, o, &mut ui);
            }
        }
    }
}

/// Tab — следующая своя армия: выбрать, открыть панель и показать (камера — на армию).
#[allow(clippy::too_many_arguments)]
pub fn army_cycle(
    keys: Res<ButtonInput<KeyCode>>,
    session: Option<ResMut<Session>>,
    world: Option<Res<SimWorldRes>>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut cam: ResMut<MapCam>,
    mut selected: ResMut<SelectedArmy>,
    mut ui: ResMut<ArmyUi>,
    mut open: ResMut<OpenWindows>,
) {
    if !keys.just_pressed(KeyCode::Tab) {
        return;
    }
    if scene.is_some_and(|s| s.battle.is_some()) {
        return;
    }
    let (Some(mut session), Some(world)) = (session, world) else {
        return;
    };
    if session.political {
        return;
    }
    let Some(k) = world.player else { return };
    let own: Vec<_> = world
        .armies
        .of_kingdom(k)
        .filter(|a| a.pos != [0, 0])
        .map(|a| (a.id, a.pos, a.in_town.then_some(a.province)))
        .collect();
    let next = own
        .iter()
        .find(|(id, ..)| selected.0.is_some_and(|s| *id > s))
        .or(own.first())
        .copied();
    let Some((id, pos, town)) = next else {
        return;
    };
    if selected.0 != Some(id) {
        ui.pending = None;
        ui.squad = None;
    }
    selected.0 = Some(id);
    if town.is_some() {
        session.selected = town;
        open.open(WinKind::Castle);
    } else {
        open.open(WinKind::Army);
    }
    cam.0.center_on(strat_of(pos));
}

/// Фигуры по армиям и лагерям ядра: новые ставит, лишние убирает, позицию и кадр обновляет.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sync_armies(
    mut commands: Commands,
    time: Res<Time>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    strat: Option<Res<StratWorld>>,
    world: Option<Res<SimWorldRes>>,
    art: Option<ResMut<KingdomArt>>,
    mut images: ResMut<Assets<Image>>,
    mut ships: ResMut<ShipArt>,
    (assets, mut layouts): (Res<AssetServer>, ResMut<Assets<TextureAtlasLayout>>),
    root: Option<Single<Entity, With<StratRoot>>>,
    selected: Res<SelectedArmy>,
    mut figs: Query<(
        Entity,
        &mut Army,
        &mut Transform,
        &mut Sprite,
        &mut Anchor,
        Option<&Children>,
    )>,
    mut squad_figs: Query<(&SquadFig, &mut Transform, &mut Sprite, &mut Visibility), Without<Army>>,
    mut banners: Query<&mut Transform, (With<ArmyBanner>, Without<Army>, Without<SquadFig>)>,
) {
    let (Some(data), Some(session), Some(strat), Some(world), Some(mut art), Some(root)) =
        (data, session, strat, world, art, root)
    else {
        return;
    };
    let root = *root;
    let setup = data.world.period(session.period);
    let a = &strat.defs.army;
    let dt = time.delta_secs();
    let w = &world.0;
    // что должно быть на карте: (id, лагерь?, держава, позиция, направление, отрядов, идёт?, на море?)
    struct Want {
        id: ArmyId,
        camp: bool,
        kingdom: Option<usize>,
        pos: Vec2,
        dir: Option<u8>,
        squads: usize,
        walking: bool,
        sea: bool,
        battle: bool,
    }
    let mut want: Vec<Want> = w
        .armies
        .armies
        .values()
        .filter(|x| x.pos != [0, 0] && !x.in_town)
        .map(|x| Want {
            id: x.id,
            camp: false,
            // Q18: лоялисты — знамя прежнего хозяина (его цвет), бунтовщики — серые
            kingdom: x
                .owner
                .or_else(|| x.rebel.filter(|r| r.loyalist).and_then(|r| r.patron)),
            pos: strat_of(x.pos),
            dir: heading_dir(x.heading),
            squads: x.squads.len() + x.engines.len(),
            walking: x.is_marching(),
            sea: x.at_sea,
            battle: x.in_battle().is_some(),
        })
        .collect();
    want.extend(w.armies.camps.iter().map(|c| Want {
        id: c.id,
        camp: true,
        kingdom: None,
        pos: strat_of(c.pos),
        dir: None,
        squads: c.squads.len(),
        walking: false,
        sea: false,
        battle: false,
    }));
    // лишние фигуры
    for (e, f, ..) in &figs {
        if !want.iter().any(|x| x.id == f.id && x.camp == f.camp) {
            commands.entity(e).despawn();
        }
    }
    let art = &mut *art;
    for x in &want {
        if figs
            .iter()
            .any(|(_, f, ..)| f.id == x.id && f.camp == x.camp)
        {
            continue;
        }
        let Some(sheets) = art.army_sheets.as_ref() else {
            return;
        };
        let color = x
            .kingdom
            .and_then(|k| setup.kingdoms.get(k))
            .map_or(NEUTRAL_COLOR, |k| k.color1);
        let key = x.kingdom.unwrap_or(usize::MAX);
        let image = match art.armies.get(&key) {
            Some(h) => h.clone(),
            None => {
                let h = army_image(&mut images, sheets, &art.ramps, color);
                art.armies.insert(key, h.clone());
                h
            }
        };
        let layout = art.army_layout.clone().unwrap_or_default();
        let fig = commands
            .spawn((
                ChildOf(root),
                Army {
                    id: x.id,
                    camp: x.camp,
                    kingdom: x.kingdom,
                    pos: x.pos,
                    dir: 0,
                    squads: 0,
                    ship: false,
                },
                Sprite::from_atlas_image(
                    image.clone(),
                    TextureAtlas {
                        layout: layout.clone(),
                        index: 0,
                    },
                ),
                anchor(a.origin, [0, 0, a.frame[0], a.frame[1]]),
                Transform::from_translation(
                    strat_local(x.pos).extend(Z_OBJECT + depth(x.pos) * Z_DEPTH + 0.0002),
                ),
            ))
            .id();
        for i in 0..crate::sim::army::ARMY_SQUADS {
            commands.spawn((
                ChildOf(fig),
                SquadFig(i),
                Sprite::from_atlas_image(
                    image.clone(),
                    TextureAtlas {
                        layout: layout.clone(),
                        index: 0,
                    },
                ),
                anchor(a.origin, [0, 0, a.frame[0], a.frame[1]]),
                Transform::from_scale(Vec3::splat(SQUAD_SCALE)),
                Visibility::Hidden,
            ));
        }
        if let Some(k) = x.kingdom
            && !x.camp
            && let (Some(banner), Some(layout)) =
                (art.army_flags.get(&k), art.banner_layout.clone())
        {
            let f = &strat.defs.flags.army;
            commands.spawn((
                ChildOf(fig),
                Sprite::from_atlas_image(banner.clone(), TextureAtlas { layout, index: 0 }),
                anchor(f.origin, [0, 0, f.frame[0], f.frame[1]]),
                FrameAnim {
                    frames: f.frames as usize,
                    fps: FLAG_FPS,
                    phase: k as f32 * 0.13,
                },
                ArmyBanner,
                Transform::from_translation(BANNER_AT),
            ));
        }
    }
    // позиция, кадр, строй отрядов
    let t_now = time.elapsed_secs();
    for (e, mut f, mut tf, mut sprite, mut anch, children) in &mut figs {
        let Some(x) = want.iter().find(|x| x.id == f.id && x.camp == f.camp) else {
            continue;
        };
        let d = x.pos - f.pos;
        f.pos = if d.length() > SNAP {
            x.pos
        } else {
            f.pos + d * (dt * 10.0).min(1.0)
        };
        if let Some(dir) = x.dir {
            f.dir = dir;
        }
        f.squads = x.squads;
        // вышла в море — корабль, высадилась — снова всадник (Q30)
        let color = x
            .kingdom
            .and_then(|k| setup.kingdoms.get(k))
            .map_or(NEUTRAL_COLOR, |k| k.color1);
        let swap = if x.sea == f.ship {
            None
        } else if x.sea {
            ships
                .sheet(&assets, &mut images, &mut layouts, &art.ramps, color)
                .map(|(i, l)| (i, l, anchor(ship::ORIGIN, [0, 0, ship::FRAME[0], ship::FRAME[1]])))
        } else {
            let image = art.armies.get(&x.kingdom.unwrap_or(usize::MAX)).cloned();
            image
                .zip(art.army_layout.clone())
                .map(|(i, l)| (i, l, anchor(a.origin, [0, 0, a.frame[0], a.frame[1]])))
        };
        if let Some((image, layout, at)) = swap {
            f.ship = x.sea;
            *sprite = Sprite::from_atlas_image(image, TextureAtlas { layout, index: 0 });
            *anch = at;
            for c in children.iter().flat_map(|c| c.iter()) {
                if let Ok(mut b) = banners.get_mut(c) {
                    b.translation = if f.ship { SHIP_BANNER_AT } else { BANNER_AT };
                }
            }
        }
        let (rows, fps, row0) = if x.walking {
            (a.walk_rows, WALK_FPS, 0)
        } else {
            (a.idle_rows, IDLE_FPS, a.walk_rows)
        };
        // фаза анимации своя у каждой фигуры: `index()` + wrapping — иначе переполнение
        // (у Bevy нижние биты сущности не обязаны быть малыми, а паника здесь убивала
        // обновление Transform — фигурки замерали на месте)
        let frame = ((t_now * fps) as u32).wrapping_add(e.index().index()) % rows.max(1);
        let index = if f.ship {
            ship::frame(f.dir, x.walking, t_now, e.index().index())
        } else {
            ((row0 + frame) * a.dirs + f.dir as u32) as usize
        };
        if let Some(atlas) = sprite.texture_atlas.as_mut() {
            atlas.index = index;
        }
        let sel = !f.camp && selected.0 == Some(f.id);
        // бой: корабль не красится — парус залило бы целиком, хватает значка и шкалы (Q30)
        sprite.color = if x.battle && !f.ship {
            Color::srgb(1.35, 0.75, 0.7)
        } else if sel {
            Color::srgb(1.25, 1.2, 1.0)
        } else if f.camp {
            Color::srgb(0.8, 0.8, 0.8)
        } else {
            Color::WHITE
        };
        tf.translation = strat_local(f.pos).extend(Z_OBJECT + depth(f.pos) * Z_DEPTH + 0.0002);
        // строй: по три в ряд позади (против направления похода)
        let fwd = dir_vec(f.dir);
        let side = Vec2::new(-fwd.y, fwd.x);
        for c in children
            .map(|c| c.iter().collect::<Vec<_>>())
            .unwrap_or_default()
        {
            let Ok((sq, mut st, mut ss, mut vis)) = squad_figs.get_mut(c) else {
                continue;
            };
            if f.ship || sq.0 >= x.squads {
                vis.set_if_neq(Visibility::Hidden);
                continue;
            }
            vis.set_if_neq(Visibility::Inherited);
            let (row, col) = ((sq.0 / 3) as f32 + 1.0, (sq.0 % 3) as f32 - 1.0);
            let off = -fwd * row * 22.0 + side * col * 18.0;
            // локальные оси фигуры: y вверх; глубина — ниже на экране ближе
            st.translation =
                Vec3::new(off.x, -off.y, (depth(f.pos + off) - depth(f.pos)) * Z_DEPTH);
            let frame =
                ((t_now * fps) as u32).wrapping_add((sq.0 as u32).wrapping_mul(3)) % rows.max(1);
            if let Some(atlas) = ss.texture_atlas.as_mut() {
                atlas.index = ((row0 + frame) * a.dirs + f.dir as u32) as usize;
            }
            ss.color = sprite.color;
        }
    }
}

/// Картинки пути: 32 стрелки `Images/PathArrows` и метка цели (`web/prepare_foreign_assets.py`), кольцо
/// под выбранной армией.
#[derive(Resource)]
pub struct PathArt {
    arrows: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
    end: Handle<Image>,
    ring: Handle<Image>,
}

/// Шаг стрелок пути, страт-px (как на кадре 131).
const ARROW_STEP: f32 = 45.0;

/// Кольцо выбора: эллипс 64 × 36 в полтора px.
fn ring_image() -> Image {
    let (w, h) = (68u32, 40u32);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = Vec2::new(x as f32 + 0.5 - 34.0, y as f32 + 0.5 - 20.0);
            let r = (p / Vec2::new(32.0, 18.0)).length();
            // толщина в долях радиуса → мягкий край
            let a = (1.0 - ((r - 1.0).abs() * 22.0 - 0.9).max(0.0)).clamp(0.0, 1.0);
            px.extend([70, 230, 40, (a * 230.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        px,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

pub fn load_path_art(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    commands.insert_resource(PathArt {
        arrows: assets.load("ui/army/path.png"),
        layout: layouts.add(TextureAtlasLayout::from_grid(
            UVec2::splat(50),
            8,
            4,
            None,
            None,
        )),
        end: assets.load("ui/army/path_end.png"),
        ring: images.add(ring_image()),
    });
}

/// Кадр стрелки по направлению на экране (y вниз): 0 — вправо, дальше против часовой стрелки.
fn arrow_frame(d: Vec2) -> usize {
    let turn = (-d.y).atan2(d.x) / std::f32::consts::TAU;
    (turn * 32.0).round().rem_euclid(32.0) as usize
}

/// Стрелки ломаной `pts` (первая точка — армия): от конца через [`ARROW_STEP`], чтобы на месте стояли,
/// пока армия идёт. Возвращает точки и кадры.
fn path_arrows(pts: &[Vec2]) -> Vec<(Vec2, usize)> {
    let mut out = Vec::new();
    let mut need = ARROW_STEP;
    for w in pts.windows(2).rev() {
        let (a, b) = (w[0], w[1]);
        let len = (b - a).length();
        let mut at = need;
        while at <= len {
            out.push((b + (a - b) * (at / len), arrow_frame(b - a)));
            at += ARROW_STEP;
        }
        need = at - len;
    }
    out
}

/// Путь выбранной армии — зелёные стрелки и метка цели; под самой армией — кольцо.
#[allow(clippy::too_many_arguments)] // система Bevy: каждый ресурс — отдельный параметр
pub fn draw_path(
    mut commands: Commands,
    art: Option<Res<PathArt>>,
    world: Option<Res<SimWorldRes>>,
    root: Option<Single<Entity, With<StratRoot>>>,
    selected: Res<SelectedArmy>,
    figs: Query<&Army>,
    marks: Query<Entity, With<PathDot>>,
    mut ring: Query<(&mut Transform, &mut Visibility), With<SelectRing>>,
    mut last: Local<(Option<[i64; 2]>, usize)>,
) {
    let (Some(art), Some(world), Some(root)) = (art, world, root) else {
        return;
    };
    let army = selected.0.and_then(|id| world.armies.get(id));
    let at = army.and_then(|x| figs.iter().find(|f| f.id == x.id && !f.camp));
    match (ring.single_mut(), at) {
        (Ok((mut tf, mut vis)), Some(f)) => {
            vis.set_if_neq(Visibility::Inherited);
            tf.translation = strat_local(f.pos).extend(Z_OBJECT + depth(f.pos) * Z_DEPTH - 0.0003);
        }
        (Ok((_, mut vis)), None) => {
            vis.set_if_neq(Visibility::Hidden);
        }
        (Err(_), Some(_)) => {
            commands.spawn((
                ChildOf(*root),
                SelectRing,
                Sprite::from_image(art.ring.clone()),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
        _ => {}
    }
    let pts: Vec<Vec2> = army
        .filter(|x| !x.path.is_empty())
        .map(|x| {
            std::iter::once(x.pos)
                .chain(x.path.iter().map(|h| h.pt))
                .map(strat_of)
                .collect()
        })
        .unwrap_or_default();
    let arrows = path_arrows(&pts);
    let key = (army.and_then(|x| x.path.last().map(|h| h.pt)), arrows.len());
    if *last == key {
        return;
    }
    *last = key;
    for e in &marks {
        commands.entity(e).despawn();
    }
    for (p, index) in arrows {
        commands.spawn((
            ChildOf(*root),
            PathDot,
            Sprite::from_atlas_image(
                art.arrows.clone(),
                TextureAtlas {
                    layout: art.layout.clone(),
                    index,
                },
            ),
            Transform::from_translation(strat_local(p).extend(Z_OBJECT + depth(p) * Z_DEPTH)),
        ));
    }
    if let Some(&end) = pts.last() {
        commands.spawn((
            ChildOf(*root),
            PathDot,
            Sprite::from_image(art.end.clone()),
            Transform::from_translation(
                strat_local(end).extend(Z_OBJECT + depth(end) * Z_DEPTH + 0.0004),
            ),
        ));
    }
}

/// Единичный вектор стороны листа (0 — вниз, по часовой… как `dir8`).
fn dir_vec(dir: u8) -> Vec2 {
    // dir8 и обратно: перебираем 8 направлений и берём то, что даёт ту же сторону
    (0..16)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 16.0;
            Vec2::new(a.cos(), a.sin())
        })
        .find(|v| dir8(*v) == dir)
        .unwrap_or(Vec2::Y)
}

/// Выбор армии ЛКМ и приказы ПКМ (без сдвига мыши) по карте.
#[allow(clippy::too_many_arguments)]
pub fn army_input(
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    cam: Res<MapCam>,
    session: Option<Res<Session>>,
    strat: Option<Res<StratWorld>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut selected: ResMut<SelectedArmy>,
    mut ui: ResMut<ArmyUi>,
    mut open: ResMut<OpenWindows>,
    mut taken: ResMut<ClickTaken>,
    figs: Query<&Army>,
    mut press: Local<[Option<(Vec2, f32)>; 2]>,
    (data, zones, mut camp): (
        Option<Res<GameData>>,
        Res<super::cursor::ZoneTargets>,
        ResMut<super::army_ui::SelectedCamp>,
    ),
) {
    if scene.is_some_and(|s| s.battle.is_some()) {
        return;
    }
    let (Some(session), Some(strat), Some(tables), Some(mut world), Some(data)) =
        (session, strat, tables, world, data)
    else {
        return;
    };
    if session.political {
        return;
    }
    let over_map = pointer.screen.filter(|_| !pointer.over_ui);
    for (i, b) in [MouseButton::Left, MouseButton::Right]
        .into_iter()
        .enumerate()
    {
        if buttons.just_pressed(b) {
            press[i] = over_map.map(|v| (v, 0.0));
        }
        if let (Some((start, moved)), Some(v)) = (press[i].as_mut(), pointer.screen) {
            *moved = moved.max((v - *start).length());
        }
    }
    // фигура под курсором: стоит над точкой армии — проверяем область чуть выше неё
    let pick = |s: Vec2| -> Option<&Army> {
        figs.iter()
            .filter(|a| (a.pos - Vec2::new(0.0, 18.0) - s).length() < PICK_RADIUS)
            .min_by(|a, b| (a.pos - s).length().total_cmp(&(b.pos - s).length()))
    };
    if buttons.just_released(MouseButton::Left)
        && let Some((v, moved)) = press[0].take()
        && moved < CLICK_SLOP
    {
        let s = cam.0.virtual_to_map(v);
        match pick(s) {
            Some(f) if !f.camp => {
                if selected.0 != Some(f.id) {
                    ui.pending = None;
                    ui.squad = None;
                            }
                selected.0 = Some(f.id);
                open.open(WinKind::Army);
                taken.0 = true;
            }
            Some(f) => {
                selected.0 = None;
                camp.0 = Some(f.id);
                open.open(WinKind::Camp);
                taken.0 = true;
            }
            _ if selected.0.is_some() => {
                // щелчок мимо — снять выбор (провинцию выбирает карта)
                selected.0 = None;
                ui.pending = None;
                open.close(WinKind::Army);
                open.close(WinKind::Recruit);
            }
            _ => {}
        }
    }
    if buttons.just_released(MouseButton::Right)
        && let Some((v, moved)) = press[1].take()
        && moved < CLICK_SLOP
        && let Some(id) = selected.0
    {
        let w = world.bypass_change_detection();
        if w.armies
            .get(id)
            .is_none_or(|a| a.owner.is_none() || a.owner != w.player)
        {
            return;
        }
        // цель — та же, что показывает курсор (Q25, `cursor::rclick_plan`): враждебная армия — атака,
        // вражеский замок — осада, деревня враждебной провинции — грабёж, лагерь наёмников — подойти
        let s = cam.0.virtual_to_map(v);
        let all: Vec<super::cursor::Fig> = figs.iter().map(|f| (f.id, f.camp, f.pos)).collect();
        let hover = super::cursor::map_hover(s, id, w, &strat, &data, &all, &zones.0);
        let Some((order, target, _)) = super::cursor::rclick_plan(ui.pending.take(), &hover) else {
            return;
        };
        match world.order_army(&tables, id, order, Some(target)) {
            Ok(()) => info!("армия {id}: {order:?} → {target:?}"),
            Err(e) => info!("армия {id}: {}", err_text(&e)),
        }
    }
}

/// Армия выбранной провинции стоит по-прежнему? Снять выбор с исчезнувшей армии.
pub fn drop_lost_selection(
    world: Option<Res<SimWorldRes>>,
    mut selected: ResMut<SelectedArmy>,
    mut open: ResMut<OpenWindows>,
) {
    let (Some(world), Some(id)) = (world, selected.0) else {
        return;
    };
    if world.armies.get(id).is_none() {
        selected.0 = None;
        open.close(WinKind::Army);
        open.close(WinKind::Recruit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_vec_round_trips() {
        for d in 0..8u8 {
            let v = dir_vec(d);
            assert_eq!(dir8(v), d, "сторона {d}");
        }
    }

    #[test]
    fn strat_of_scales_world() {
        let s = strat_of([1600 * MPX, 1600 * MPX]);
        assert_eq!(s, Vec2::new(1600.0, 900.0));
    }

    #[test]
    fn path_arrows_stay_put_while_army_walks() {
        assert_eq!(arrow_frame(Vec2::X), 0);
        assert_eq!(arrow_frame(Vec2::NEG_Y), 8); // вверх по экрану
        assert_eq!(arrow_frame(Vec2::NEG_X), 16);
        assert_eq!(arrow_frame(Vec2::Y), 24);
        let end = [Vec2::new(200.0, 0.0), Vec2::new(200.0, 100.0)];
        let far = path_arrows(&[Vec2::ZERO, end[0], end[1]]);
        assert_eq!(far.len(), 6);
        let near = path_arrows(&[Vec2::new(60.0, 0.0), end[0], end[1]]);
        assert_eq!(near[..], far[..near.len()]);
    }
}
