//! Вера (Q12) в Bevy: окно «Церковь» (C) — вера державы, провинция (обращение, ассимиляция, взятие власти),
//! смена государственной веры, папство (пожертвование, прощение, свой папа: отлучение и поход, просьба вести
//! поход), православная церковь (автокефалия, «преклонить колено»), джихад; религиозный вид политкарты
//! (Num4): цвета по живому состоянию веры и горящий значок у столиц отлучённых и автокефальных.
//!
//! Сим — `crate::sim::religion*` поверх [`SimWorldRes`]. Оформление своё (тёмная панель, рамка, текстовые
//! кнопки, свои русские строки), значок — процедурное пламя 18×18.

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
use crate::data::politmap::ProvinceId;
use crate::data::screens::IRect;
use crate::sim::religion::*;
use crate::sim::tables::{Faith, ReligionState};
use crate::sim::{SimTables, SimWorld};
use crate::view::polit_lut::LUT_W;
use crate::view::{Place, virtual_to_world};

/// Окно «Церковь».
pub const WIN: IRect = IRect::new(162, 96, 700, 560);
const CLOSE: IRect = IRect::new(WIN.x + WIN.w - 30, WIN.y + 8, 22, 20);

const BACK: Color = Color::srgba(0.07, 0.07, 0.09, 0.97);
const FRAME: Color = Color::srgb(0.55, 0.50, 0.70);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
const TEXT: Color = Color::srgb(0.90, 0.86, 0.76);
const DIM: Color = Color::srgb(0.52, 0.48, 0.40);
const RED: Color = Color::srgb(0.92, 0.38, 0.30);
const GREEN: Color = Color::srgb(0.50, 0.85, 0.45);
const BUTTON: Color = Color::srgba(0.18, 0.16, 0.24, 1.0);
const BUTTON_OFF: Color = Color::srgba(0.11, 0.11, 0.13, 1.0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Convert(ProvinceId),
    Adopt(ProvinceId),
    Authority(ProvinceId),
    Change(Faith),
    Donate,
    Ask,
    Excommunicate(usize),
    Crusade(usize),
    AnswerCrusade(bool),
    Autocephaly,
    Kneel,
    Jihad,
    EndJihad,
    ReturnRome,
}

#[derive(Clone, Debug)]
struct Hit {
    rect: IRect,
    act: Option<Act>,
    tip: String,
}

#[derive(Resource, Default)]
struct RelHits(Vec<Hit>);

#[derive(Resource, Default, Debug)]
struct RelUi {
    msg: String,
}

#[derive(Resource)]
struct FlameArt(Handle<Image>);

#[derive(Component)]
struct RelContent;

#[derive(Component)]
struct FlameIcon;

pub struct ReligionPlugin;

impl Plugin for ReligionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RelUi>()
            .init_resource::<RelHits>()
            .add_systems(Startup, spawn_religion_ui)
            .add_systems(
                Update,
                (
                    religion_setup,
                    religion_keys,
                    religion_input,
                    rebuild_window,
                    update_flames,
                )
                    .chain()
                    .after(super::ui::ui_clicks),
            );
    }
}

// ---------------------------------------------------------------------------------------------
// старт
// ---------------------------------------------------------------------------------------------

/// Пламя 18×18: тёмный круг, оранжево-жёлтый язык огня.
fn flame_image() -> Image {
    const N: usize = 18;
    let mut px = vec![0u8; N * N * 4];
    for y in 0..N as i32 {
        for x in 0..N as i32 {
            let i = (y as usize * N + x as usize) * 4;
            let (dx, dy) = (2 * x - 17, 2 * y - 17);
            if dx * dx + dy * dy <= 17 * 17 {
                px[i..i + 4].copy_from_slice(&[24, 14, 10, 170]);
            }
            // язык: ширина растёт книзу, острый верх, скруглённый низ
            let h = y - 2;
            if (0..14).contains(&h) {
                let half = h * 5 / 13 - (h > 11) as i32;
                if (x - 9).abs() <= half {
                    let inner = (x - 9).abs() <= half / 2 && h > 5;
                    let c = if inner {
                        [255, 226, 90, 255]
                    } else {
                        [236, 110, 30, 255]
                    };
                    px[i..i + 4].copy_from_slice(&c);
                }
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

fn spawn_religion_ui(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(FlameArt(images.add(flame_image())));
    let z = Z_WINDOW + 2.0 * WinKind::ALL.len() as f32 + 6.0;
    let root = commands
        .spawn((
            UiWindow {
                kind: WinKind::Religion,
                rect: WIN,
                close: Some(CLOSE),
            },
            Transform::from_translation(
                virtual_to_world(Vec2::new(WIN.x as f32, WIN.y as f32)).extend(z),
            ),
            Visibility::Hidden,
        ))
        .id();
    let (w, h) = (WIN.w as f32, WIN.h as f32);
    for (x, y, sw, sh, c, zz) in [
        (-2.0, 2.0, w + 4.0, h + 4.0, FRAME, 0.0),
        (0.0, 0.0, w, h, BACK, 0.1),
    ] {
        commands.spawn((
            ChildOf(root),
            Sprite::from_color(c, Vec2::new(sw, sh)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(x, y, zz),
        ));
    }
    commands.spawn((
        ChildOf(root),
        BitmapText::new("×", "mon_cor_18").color(GOLD),
        Transform::from_xyz(
            (CLOSE.x - WIN.x + 5) as f32,
            -((CLOSE.y - WIN.y) as f32),
            0.5,
        ),
    ));
    commands.spawn((
        ChildOf(root),
        RelContent,
        Transform::from_xyz(0.0, 0.0, 0.5),
        Visibility::Inherited,
    ));
}

/// Вера заводится, когда есть мир (первый такт тоже заведёт — здесь, чтобы окно сразу было полным).
fn religion_setup(tables: Option<Res<SimTablesRes>>, world: Option<ResMut<SimWorldRes>>) {
    let (Some(tables), Some(mut world)) = (tables, world) else {
        return;
    };
    if !world.religion.ready {
        world.init_religion(&tables);
        info!("вера: заведена, папа {}", world.religion.pope.name);
    }
}

// ---------------------------------------------------------------------------------------------
// клавиши и щелчки
// ---------------------------------------------------------------------------------------------

fn religion_keys(keys: Res<ButtonInput<KeyCode>>, world: Option<Res<SimWorldRes>>, mut open: ResMut<OpenWindows>, mut ui: ResMut<RelUi>) {
    if world.is_none() || !keys.just_pressed(KeyCode::KeyC) {
        return;
    }
    if open.is_open(WinKind::Religion) {
        open.close(WinKind::Religion);
    } else {
        ui.msg.clear();
        open.open(WinKind::Religion);
    }
}

fn kingdom_ru(data: &GameData, session: &Session, k: usize) -> String {
    session
        .setup(&data.world)
        .kingdoms
        .get(k)
        .map_or_else(|| "?".into(), |x| x.name.ru.clone())
}

fn province_ru(data: &GameData, id: ProvinceId) -> String {
    data.world
        .province(id)
        .map_or_else(|| "?".into(), |p| p.name.ru.clone())
}

#[allow(clippy::too_many_arguments)]
fn religion_input(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    hits: Res<RelHits>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    open: Res<OpenWindows>,
    mut ui: ResMut<RelUi>,
) {
    if !buttons.just_pressed(MouseButton::Left) || !open.is_open(WinKind::Religion) {
        return;
    }
    let (Some(tables), Some(mut world), Some(data), Some(session)) = (tables, world, data, session)
    else {
        return;
    };
    let Some(v) = pointer.at(Place::Center) else { return };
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
    let name = |k: usize| kingdom_ru(&data, &session, k);
    let err = |e: RelError| e.text_ru();
    let msg = match act {
        Act::Convert(id) => match world.start_conversion(t, id) {
            Ok(c) => format!(
                "{}: клирик начал обращение ({} с).",
                province_ru(&data, id),
                c.ms / 1000
            ),
            Err(e) => err(e),
        },
        Act::Adopt(id) => match world.adopt_population(t, id) {
            Ok(b) => format!("{}: жители приняли нас ({b} книг).", province_ru(&data, id)),
            Err(e) => err(e),
        },
        Act::Authority(id) => match world.take_authority(t, id) {
            Ok(()) => format!("{}: власть перешла к нам.", province_ru(&data, id)),
            Err(e) => err(e),
        },
        Act::Change(f) => match world.change_religion(t, p, f) {
            Ok(spun) if spun.is_empty() => format!("Держава приняла веру: {}.", faith_ru(f)),
            Ok(spun) => format!(
                "Держава приняла веру: {}. Откололись: {}.",
                faith_ru(f),
                spun.iter()
                    .map(|&id| province_ru(&data, id as ProvinceId))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Err(e) => err(e),
        },
        Act::Donate => match world.donate_to_pope(t, p) {
            Ok(()) => "Пожертвование принято: папа и католики довольны.".into(),
            Err(e) => err(e),
        },
        Act::Ask => match world.ask_forgiveness(t, p) {
            Ok(true) => "Папа простил нас: отлучение снято.".into(),
            Ok(false) => "Просьба услышана, но прощения пока нет.".into(),
            Err(e) => err(e),
        },
        Act::Excommunicate(k) => match world.excommunicate(t, p, k) {
            Ok(true) => format!("Папа отлучил от церкви: {}.", name(k)),
            Ok(false) => "Злоупотребление: папа вышел из-под нашей воли и отлучил нас!".into(),
            Err(e) => err(e),
        },
        Act::Crusade(k) => match world.call_crusade(t, p, k) {
            Ok(()) => format!("Объявлен крестовый поход: {}.", name(k)),
            Err(e) => err(e),
        },
        Act::AnswerCrusade(yes) => match world.answer_crusade(t, yes) {
            Ok(()) if yes => "Мы ведём крестовый поход.".into(),
            Ok(()) => "Мы отказались вести поход.".into(),
            Err(e) => err(e),
        },
        Act::Autocephaly => match world.declare_autocephaly(t, p) {
            Ok(()) => "Объявлена автокефалия: у нас свой патриарх.".into(),
            Err(e) => err(e),
        },
        Act::Kneel => match world.kneel(t, p) {
            Ok(()) => "Мы снова подчинились престолу православия.".into(),
            Err(e) => err(e),
        },
        Act::Jihad => match world.declare_jihad(t, p) {
            Ok(()) => "Объявлен джихад.".into(),
            Err(e) => err(e),
        },
        Act::EndJihad => {
            world.end_jihad(t, p);
            "Джихад окончен.".into()
        }
        Act::ReturnRome => match world.return_rome(t, p) {
            Ok(()) => "Рим возвращён папе.".into(),
            Err(e) => err(e),
        },
    };
    info!("вера: {act:?} → {msg}");
    ui.msg = msg;
}

// ---------------------------------------------------------------------------------------------
// окно
// ---------------------------------------------------------------------------------------------

struct Paint<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    parent: Entity,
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
    fn text(&mut self, s: impl Into<String>, font: &str, color: Color, x: i32, y: i32, w: f32, a: Align) {
        self.commands.spawn((
            ChildOf(self.parent),
            BitmapText::new(s, font).color(color).align(a).width(w),
            Transform::from_xyz(x as f32, -y as f32, 0.6),
        ));
    }

    fn line(&mut self, s: impl Into<String>, color: Color, x: i32, y: i32) {
        self.text(s, "arial_10", color, x, y, 320.0, Align::Left);
    }

    /// Кнопка-строка; `Err(причина)` — погашена, причина — в подсказке.
    fn button(&mut self, x: i32, y: i32, w: i32, label: &str, act: Result<Act, String>, tip: &str) {
        let on = act.is_ok();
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
        let (act, tip) = match act {
            Ok(a) => (Some(a), tip.to_owned()),
            Err(why) if tip.is_empty() => (None, why),
            Err(why) => (None, format!("{why} {tip}")),
        };
        self.hits.push(Hit {
            rect: IRect::new(WIN.x + x, WIN.y + y, w, 19),
            act,
            tip,
        });
    }
}

fn mmss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn state_color(st: ReligionState) -> Color {
    let [r, g, b] = religion_rgb(st);
    // яркие цвета карты на тёмной панели — чуть осветлить
    Color::srgb_u8(r / 2 + 100, g / 2 + 100, b / 2 + 100)
}

#[allow(clippy::too_many_arguments)]
fn rebuild_window(
    mut commands: Commands,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    open: Res<OpenWindows>,
    ui: Res<RelUi>,
    pointer: Res<UiPointer>,
    content: Option<Single<Entity, With<RelContent>>>,
    mut hits: ResMut<RelHits>,
    mut hint: Local<String>,
) {
    let (Some(tables), Some(world), Some(data), Some(session), Some(content)) =
        (tables, world, data, session, content)
    else {
        return;
    };
    if !open.is_open(WinKind::Religion) {
        if !hits.0.is_empty() {
            hits.0.clear();
        }
        return;
    }
    let tip = pointer
        .at(Place::Center)
        .and_then(|v| hits.0.iter().find(|h| h.rect.contains(v.x, v.y)))
        .map(|h| h.tip.clone())
        .unwrap_or_default();
    let tip_changed = *hint != tip;
    if !(open.is_changed() || world.is_changed() || ui.is_changed() || session.is_changed() || tip_changed) {
        return;
    }
    *hint = tip.clone();
    let Some(p) = world.player else { return };
    let t: &SimTables = &tables;
    let w: &SimWorld = &world;
    let rt = RelTables::from_sim(t);
    let root = *content;
    commands.entity(root).despawn_children();
    let mut pa = Paint {
        commands: &mut commands,
        parent: root,
        hits: Vec::new(),
    };
    let name = |k: usize| kingdom_ru(&data, &session, k);
    let st = w.religion_state(p);
    let now = w.tick_time_ms();
    pa.text(
        format!("Церковь — {}", name(p)),
        "old_eng_18",
        GOLD,
        0,
        10,
        WIN.w as f32,
        Align::Center,
    );
    pa.fill(FRAME, 12, 38, WIN.w - 24, 1, 0.3);

    // ---- левая колонка: держава и церковь ----
    let (x0, mut y) = (16, 48);
    pa.text("Вера державы", "mon_cor_14", GOLD, x0, y, 300.0, Align::Left);
    y += 20;
    pa.fill(state_color(st), x0, y + 2, 10, 10, 0.4);
    pa.line(state_ru(st), state_color(st), x0 + 16, y);
    y += 15;
    let m = t.religion_mod(st);
    pa.line(
        format!(
            "Золото {:+} %, книги {:+} %, благочестие {:+} %, мораль {:+}",
            m.gold_pct, m.books_pct, m.piety_pct, m.morale
        ),
        TEXT,
        x0,
        y,
    );
    y += 15;
    let kd = &w.kingdoms[p];
    pa.line(
        format!(
            "Благочестие {}/{} (за такт {}{}), золото {}, Сила {:+}",
            kd.treasury.piety,
            kd.treasury.max_piety,
            kd.piety.total,
            if w.piety_stopped(p) { ", приход остановлен" } else { "" },
            kd.treasury.gold,
            kd.power
        ),
        TEXT,
        x0,
        y,
    );
    y += 15;
    let n = w.faith_counts(p);
    pa.line(
        format!(
            "Провинции: католич. {}, правосл. {}, мусульм. {}, языч. {}",
            n[0], n[1], n[2], n[3]
        ),
        DIM,
        x0,
        y,
    );
    y += 22;

    // папство
    let target = session
        .selected
        .and_then(|id| w.province(id))
        .and_then(|pr| pr.owner)
        .filter(|&o| o != p && w.alive(o));
    if matches!(st.faith(), Faith::Catholic) {
        pa.text("Папство", "mon_cor_14", GOLD, x0, y, 300.0, Align::Left);
        y += 20;
        let pope = &w.religion.pope;
        if w.papacy().is_none() {
            pa.line("Папства нет: Рим взят.", RED, x0, y);
            y += 15;
        } else {
            let holder = match pope.holder {
                Some((k, _)) if k == p => "наш клирик".to_owned(),
                Some((k, _)) => format!("клирик державы {}", name(k)),
                None => "в Ватикане".to_owned(),
            };
            pa.line(
                format!(
                    "Папа {} — {holder}; жить ещё ≈{}",
                    pope.name,
                    mmss(pope.die_ms.saturating_sub(now))
                ),
                TEXT,
                x0,
                y,
            );
            y += 15;
            let score = w.excom_score_of(t, p);
            pa.line(
                format!("Отношение к папе {}, счёт отлучения {score}", w.pope_relation(p)),
                if score <= rt.cex_threshold { RED } else { TEXT },
                x0,
                y,
            );
            y += 15;
            pa.line(
                format!(
                    "Отлучат при счёте ≤ {}, простят при ≥ {}",
                    rt.cex_threshold, rt.cex_restore
                ),
                DIM,
                x0,
                y,
            );
            y += 15;
            if let Some(c) = &w.religion.crusade {
                pa.line(
                    format!(
                        "Крестовый поход: {} против {}, ещё {}",
                        name(c.leader),
                        name(c.target),
                        mmss(c.until_ms.saturating_sub(now))
                    ),
                    GOLD,
                    x0,
                    y,
                );
                y += 15;
            }
            y += 4;
            let gate = |r: Result<(), RelError>| r.map_err(|e| e.text_ru());
            let donate = gate(if !w.catholic_realm(p) {
                Err(RelError::WrongFaith)
            } else if kd.treasury.piety < rt.donate_piety {
                Err(RelError::NoPiety(rt.donate_piety))
            } else {
                Ok(())
            });
            pa.button(
                x0,
                y,
                160,
                &format!("Пожертвовать ({} благ.)", rt.donate_piety),
                donate.map(|_| Act::Donate),
                &format!(
                    "Папа +{}, неотлучённые католики +{}.",
                    rt.donate_pope_rel, rt.donate_ne_rel
                ),
            );
            let ask = gate(if !w.excommunicated(p) {
                Err(RelError::NotExcommunicated)
            } else if kd.treasury.piety < rt.ask_piety {
                Err(RelError::NoPiety(rt.ask_piety))
            } else {
                Ok(())
            });
            pa.button(
                x0 + 166,
                y,
                160,
                &format!("Просить прощения ({})", rt.ask_piety),
                ask.map(|_| Act::Ask),
                &format!("Папа +{}, католики +{}.", rt.ask_pope_rel, rt.ask_ne_rel),
            );
            y += 23;
            if w.own_pope(p).is_some() {
                let tgt = target.ok_or_else(|| "Выберите на карте провинцию державы-цели.".to_owned());
                let ex = tgt.clone().and_then(|k| {
                    if !w.catholic_realm(k) || w.excommunicated(k) {
                        Err("Отлучить можно только неотлучённого католика.".into())
                    } else {
                        Ok(Act::Excommunicate(k))
                    }
                });
                let ex_tip = match target {
                    Some(k) if w.excom_score_of(t, k) >= rt.cex_restore => format!(
                        "Осторожно: {} не ссорилась с Ватиканом (счёт {}) — злоупотребление, папа отлучит нас.",
                        name(k),
                        w.excom_score_of(t, k)
                    ),
                    Some(k) => format!("Счёт {}: {}.", name(k), w.excom_score_of(t, k)),
                    None => String::new(),
                };
                pa.button(
                    x0,
                    y,
                    160,
                    &format!("Отлучить ({} благ.)", rt.c_player_piety),
                    ex,
                    &ex_tip,
                );
                let cr = tgt.and_then(|k| {
                    if w.religion.crusade.is_some() {
                        Err("Поход уже идёт.".into())
                    } else if w.religion_state(k) == ReligionState::Catholic {
                        Err("На верных католиков поход не объявляют.".into())
                    } else {
                        Ok(Act::Crusade(k))
                    }
                });
                pa.button(
                    x0 + 166,
                    y,
                    160,
                    &format!("Объявить поход ({})", rt.c_player_piety),
                    cr,
                    &target.map_or_else(String::new, |k| {
                        format!("Очки похода против {}: {}.", name(k), w.crusade_score(t, k))
                    }),
                );
                y += 23;
            }
            if let Some(o) = &w.religion.crusade_offer
                && o.kingdom == p
            {
                pa.fill(Color::srgba(0.35, 0.25, 0.08, 0.8), x0 - 4, y - 2, 334, 44, 0.25);
                pa.line(
                    format!(
                        "Папа просит нас вести поход против {} ({}).",
                        name(o.target),
                        mmss(o.until_ms.saturating_sub(now))
                    ),
                    GOLD,
                    x0,
                    y,
                );
                y += 18;
                pa.button(
                    x0,
                    y,
                    120,
                    "Вести поход",
                    Ok(Act::AnswerCrusade(true)),
                    &format!("Католики +{}; война с целью.", rt.c_agree_rel_ne),
                );
                pa.button(
                    x0 + 126,
                    y,
                    120,
                    "Отказаться",
                    Ok(Act::AnswerCrusade(false)),
                    &format!(
                        "«Ошибки» {}, католики {} (с другом цели — без «ошибок»).",
                        rt.c_refuse_err, rt.c_refuse_rel_ne
                    ),
                );
                y += 26;
            }
        }
    }
    // Рим у нас
    if let Some(rome) = w.province_by_key("Rome")
        && rome.owner == Some(p)
        && w.kingdom_index(PAPACY_KEY).is_some()
    {
        pa.button(
            x0,
            y,
            200,
            "Вернуть Рим папе",
            Ok(Act::ReturnRome),
            &format!(
                "Католики +{}, папа +{}.",
                rt.rome_back_cath, rt.rome_back_pope
            ),
        );
        y += 24;
    }

    // православная церковь
    if st.faith() == Faith::Orthodox {
        pa.text("Православная церковь", "mon_cor_14", GOLD, x0, y, 300.0, Align::Left);
        y += 20;
        let head = w.byzantium().map_or_else(|| "главы нет".to_owned(), name);
        pa.line(format!("Престол: {head}"), TEXT, x0, y);
        y += 15;
        if let Some(&(id, die)) = w.religion.patriarchs.get(&p) {
            let pn = w.kingdoms[p]
                .court
                .get(id)
                .map_or_else(String::new, |k| k.name.clone());
            pa.line(
                format!("Наш патриарх {pn}; жить ещё ≈{}", mmss(die.saturating_sub(now))),
                TEXT,
                x0,
                y,
            );
            y += 17;
            pa.button(
                x0,
                y,
                200,
                "Преклонить колено",
                Ok(Act::Kneel),
                &format!(
                    "Снова подчинённая церковь, мир с престолом; патриарх уйдёт. Подчинённые +{}.",
                    rt.orth_dep_rel
                ),
            );
            y += 24;
        } else {
            let q = w.autocephaly_quote(p, t);
            let tip = match &q {
                Ok((pi, g, _)) => format!(
                    "{pi} благочестия + {g} золота. Подчинённые православные {}; престол объявит войну, если отношение ниже {}.",
                    rt.orth_ind_rel, rt.orth_byz_war
                ),
                Err(_) => String::new(),
            };
            let act = q.map_err(|e| e.text_ru()).and_then(|(pi, g, _)| {
                if kd.treasury.piety < pi {
                    Err(RelError::NoPiety(pi).text_ru())
                } else if kd.treasury.gold < g {
                    Err(RelError::NoGold(g).text_ru())
                } else {
                    Ok(Act::Autocephaly)
                }
            });
            pa.button(x0, y, 200, "Объявить автокефалию", act, &tip);
            y += 24;
        }
    }

    // джихад
    if st == ReligionState::Muslim {
        pa.text("Джихад", "mon_cor_14", GOLD, x0, y, 300.0, Align::Left);
        y += 20;
        if let Some(j) = w.religion.jihads.get(&p) {
            pa.line(
                format!(
                    "Идёт {}; воинов появилось {} (ждут армию: {}).",
                    mmss(now.saturating_sub(j.since_ms)),
                    j.spawned,
                    w.religion.jihad_spawns.iter().filter(|s| s.kingdom == p).count()
                ),
                GOLD,
                x0,
                y,
            );
            y += 17;
            pa.button(x0, y, 200, "Окончить джихад", Ok(Act::EndJihad), "");
        } else {
            let act = w.jihad_allowed(p).map_err(|e| e.text_ru()).and_then(|_| {
                if kd.treasury.piety < rt.jihad_piety {
                    Err(RelError::NoPiety(rt.jihad_piety).text_ru())
                } else if kd.treasury.gold < rt.jihad_gold {
                    Err(RelError::NoGold(rt.jihad_gold).text_ru())
                } else {
                    Ok(Act::Jihad)
                }
            });
            pa.button(
                x0,
                y,
                200,
                &format!("Объявить джихад ({} + {})", rt.jihad_piety, rt.jihad_gold),
                act,
                "Только для обороны: воины каждые 7–15 с и у мечетей раз в 1–2 мин; приход благочестия встанет, Сила падает.",
            );
        }
    }

    // ---- правая колонка: провинция ----
    let (x1, mut y) = (360, 48);
    pa.fill(FRAME, 350, 46, 1, 420, 0.3);
    let sel = session.selected.and_then(|id| w.province(id));
    match sel {
        Some(pr) if pr.owner == Some(p) => {
            let id = pr.id;
            pa.text(
                format!("Провинция {}", province_ru(&data, id)),
                "mon_cor_14",
                GOLD,
                x1,
                y,
                320.0,
                Align::Left,
            );
            y += 20;
            let own = st.faith();
            pa.line(
                format!("Жители: вера {}", faith_ru(pr.faith)),
                if pr.faith == own { GREEN } else { RED },
                x1,
                y,
            );
            y += 15;
            let gov = pr
                .governor
                .and_then(|g| w.kingdoms[p].court.get(g))
                .map_or_else(|| "нет наместника".to_owned(), |k| {
                    format!("наместник {} ({}★)", k.name, k.stars)
                });
            pa.line(gov, DIM, x1, y);
            y += 20;
            // обращение
            if let Some(c) = w.conversion_of(id) {
                let total = c.done_ms.saturating_sub(c.started_ms).max(1);
                let done = now.saturating_sub(c.started_ms).min(total);
                pa.line(
                    format!(
                        "Обращение: {} из {} с",
                        done / 1000,
                        total / 1000
                    ),
                    GOLD,
                    x1,
                    y,
                );
                pa.fill(DIM, x1, y + 15, 300, 4, 0.35);
                pa.fill(GOLD, x1, y + 15, (300 * done / total) as i32, 4, 0.4);
                y += 26;
            } else {
                let q = w.convert_quote(t, id);
                let label = match &q {
                    Ok(q) => format!("Обратить ({} благ. + {} зол., {} с)", q.cost.piety, q.cost.gold, q.cost.ms / 1000),
                    Err(_) => "Обратить провинцию".to_owned(),
                };
                let tip = match &q {
                    Ok(q) => format!(
                        "Провал {} % (75 − 10 × ★ − 5 × талант короля); при провале клирик гибнет с шансом {} %. Успех — клирику звезда.",
                        q.fail_pct, q.kill_pct
                    ),
                    Err(_) => String::new(),
                };
                let act = q.map_err(|e| e.text_ru()).and_then(|q| {
                    if kd.treasury.piety < q.cost.piety {
                        Err(RelError::NoPiety(q.cost.piety).text_ru())
                    } else if kd.treasury.gold < q.cost.gold {
                        Err(RelError::NoGold(q.cost.gold).text_ru())
                    } else {
                        Ok(Act::Convert(id))
                    }
                });
                pa.button(x1, y, 320, &label, act, &tip);
                y += 24;
            }
            // ассимиляция
            let aq = w.adopt_quote(t, id);
            let label = match &aq {
                Ok(b) => format!("Ассимилировать ({b} книг, ностальгия {})", pr.mood.nostalgia.value),
                Err(_) => "Ассимилировать жителей".to_owned(),
            };
            let act = aq.map_err(|e| e.text_ru()).and_then(|b| {
                if kd.treasury.books < b {
                    Err(RelError::NoBooks(b).text_ru())
                } else {
                    Ok(Act::Adopt(id))
                }
            });
            pa.button(
                x1,
                y,
                320,
                &label,
                act,
                &format!("{} книг за очко ностальгии.", rt.adopt_books),
            );
            y += 24;
            // власть
            if w.authority_pending(id) {
                pa.line(
                    format!(
                        "Город ещё не под нашей властью: {}",
                        mmss(pr.mood.loyalists_ms)
                    ),
                    Color::srgb(0.75, 0.45, 0.85),
                    x1,
                    y,
                );
                y += 16;
                let act = if kd.treasury.gold < rt.realm_convert_gold {
                    Err(RelError::NoGold(rt.realm_convert_gold).text_ru())
                } else if kd.treasury.piety < rt.realm_convert_piety {
                    Err(RelError::NoPiety(rt.realm_convert_piety).text_ru())
                } else {
                    Ok(Act::Authority(id))
                };
                pa.button(
                    x1,
                    y,
                    320,
                    &format!(
                        "Взять власть сейчас ({} зол. + {} благ.)",
                        rt.realm_convert_gold, rt.realm_convert_piety
                    ),
                    act,
                    "",
                );
                y += 24;
            }
        }
        Some(pr) => {
            let owner = pr.owner.map_or_else(|| "ничья".to_owned(), name);
            pa.text(
                format!("Провинция {} ({owner})", province_ru(&data, pr.id)),
                "mon_cor_14",
                GOLD,
                x1,
                y,
                320.0,
                Align::Left,
            );
            y += 20;
            pa.line(format!("Жители: вера {}", faith_ru(pr.faith)), TEXT, x1, y);
            y += 15;
            if let Some(o) = pr.owner {
                let ost = w.religion_state(o);
                pa.line(format!("Держава: {}", state_ru(ost)), state_color(ost), x1, y);
                y += 15;
                if w.catholic_realm(o) {
                    pa.line(format!("Счёт отлучения: {}", w.excom_score_of(t, o)), TEXT, x1, y);
                    y += 15;
                }
                pa.line(format!("Очки похода против неё: {}", w.crusade_score(t, o)), DIM, x1, y);
                y += 20;
            }
        }
        None => {
            pa.line("Выберите провинцию на карте.", DIM, x1, y);
            y += 20;
        }
    }

    // смена веры
    y = y.max(250);
    pa.text("Смена государственной веры", "mon_cor_14", GOLD, x1, y, 320.0, Align::Left);
    y += 20;
    for f in [Faith::Catholic, Faith::Orthodox, Faith::Muslim] {
        if f == st.faith() {
            continue;
        }
        let Ok(q) = w.change_quote(t, p, f) else { continue };
        let label = format!(
            "{} — {}/{} пров., {} + {}",
            faith_ru(f),
            q.have,
            q.need,
            q.piety,
            q.gold
        );
        let act = if q.have < q.need {
            Err(RelError::FewProvinces(q.have, q.need).text_ru())
        } else if kd.treasury.piety < q.piety {
            Err(RelError::NoPiety(q.piety).text_ru())
        } else if kd.treasury.gold < q.gold {
            Err(RelError::NoGold(q.gold).text_ru())
        } else {
            Ok(Act::Change(f))
        };
        pa.button(
            x1,
            y,
            320,
            &label,
            act,
            &format!(
                "Сила {}, прежние единоверцы {}, новые +{}; {} пров. иной веры откалываются с шансом {} %.",
                rt.change_kp,
                rt.change_old_rel,
                if st == ReligionState::Pagan { rt.change_new_rel_pagan } else { rt.change_new_rel },
                q.at_risk,
                q.spin_pct
            ),
        );
        y += 24;
    }

    // ---- низ ----
    if !ui.msg.is_empty() {
        pa.text(ui.msg.clone(), "mon_cor_14", GOLD, 16, 478, (WIN.w - 32) as f32, Align::Left);
    }
    pa.fill(FRAME, 12, 520, WIN.w - 24, 1, 0.3);
    let line = if tip.is_empty() {
        "C — закрыть · Num4 — религиозный вид · провинция — щелчком по карте".to_owned()
    } else {
        tip
    };
    pa.text(line, "arial_10", DIM, 14, 528, (WIN.w - 28) as f32, Align::Left);
    hits.0 = std::mem::take(&mut pa.hits);
}

// ---------------------------------------------------------------------------------------------
// религиозный вид
// ---------------------------------------------------------------------------------------------

/// Раскраска LUT политкарты по живой вере (Num4): строка 0 — состояние веры владельца, строка 1 —
/// штриховка цветом веры жителей, если она другая. Вызывается из `polit::update_polit_layer`.
pub fn recolor_lut(lut: &mut [u8], w: &SimWorld) {
    for pr in &w.provinces {
        let id = pr.id as usize;
        if id >= LUT_W {
            continue;
        }
        let Some(k) = pr.owner else { continue };
        let st = w.kingdoms[k].religion;
        let [r, g, b] = religion_rgb(st);
        let i = id * 4;
        lut[i..i + 4].copy_from_slice(&[r, g, b, 255]);
        let j = (LUT_W + id) * 4;
        let hatch = if pr.faith != st.faith() {
            let [r, g, b] = religion_rgb(ReligionState::initial(pr.faith));
            [r, g, b, 255]
        } else {
            [0, 0, 0, 0]
        };
        lut[j..j + 4].copy_from_slice(&hatch);
    }
}

#[allow(clippy::too_many_arguments)]
fn update_flames(
    mut commands: Commands,
    art: Option<Res<FlameArt>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    pm: Option<Res<Politmap>>,
    session: Option<Res<Session>>,
    root: Option<Single<Entity, With<MapRoot>>>,
    icons: Query<Entity, With<FlameIcon>>,
    mut last: Local<Vec<u16>>,
) {
    let (Some(art), Some(world), Some(data), Some(pm), Some(session), Some(root)) =
        (art, world, data, pm, session, root)
    else {
        return;
    };
    if !world.is_changed() && !session.is_changed() {
        return;
    }
    let mut now: Vec<u16> = Vec::new();
    if session.political && session.filter == PolitFilter::Religion {
        for k in 0..world.kingdoms.len() {
            if !world.alive(k) || !burning_icon(world.kingdoms[k].religion) {
                continue;
            }
            let cap = world.kingdoms[k]
                .capital
                .filter(|&c| world.province(c).is_some_and(|pr| pr.owner == Some(k)))
                .or_else(|| world.kingdoms[k].provinces.first().copied());
            if let Some(c) = cap {
                now.push(c as u16);
            }
        }
    }
    if *last == now {
        return;
    }
    for e in &icons {
        commands.entity(e).despawn();
    }
    for &cap in &now {
        let Some(info) = data.world.province(cap as _) else {
            continue;
        };
        let at = map_local(castle_px(&pm, info.castle_pt)) + Vec2::new(-6.0, 6.0);
        commands.spawn((
            ChildOf(*root),
            FlameIcon,
            MapMarker { min_zoom: 0.0 },
            Sprite::from_image(art.0.clone()),
            Anchor::BOTTOM_LEFT,
            Transform::from_translation(at.extend(1.9)),
        ));
    }
    *last = now;
}
