//! Выборы императора (Q19) в Bevy: окно выборов, строка императора и срока выборов под «Силой державы».
//!
//! Сим — `crate::sim::elections*` поверх [`SimWorldRes`]. Окно — своё оформление по образцу аудиенции Q11
//! (тёмная панель, золотая рамка, текстовые кнопки, свои русские строки): кандидаты с Силой, провинциями и
//! голосами; выборщики с очками за каждого кандидата (подсказка — слагаемые формулы), голос; кнопки стадии —
//! выдвинуться / отказаться, «за» / воздержаться, признать / отказаться и воевать.
//!
//! Окно открывается само, когда выборы ждут игрока или кончились. Клавиши: `Y` — окно выборов (без выборов —
//! рейтинг Силы и срок), `Shift+Y` — выборы сейчас (отладка, smoke). Заявка на титул — плашка окна семьи
//! (`family.rs`, `Act::ClaimTitle` → [`SimWorld::claim_title`]).

use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::load::{GameData, Session};
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, BitmapText};
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind, Z_WINDOW};
use crate::data::screens::IRect;
use crate::sim::elections::*;
use crate::sim::{SimTables, SimWorld};
use crate::view::virtual_to_world;

/// Окно выборов (как аудиенция Q11).
pub const WIN: IRect = IRect::new(162, 96, 700, 560);
const CLOSE: IRect = IRect::new(WIN.x + WIN.w - 30, WIN.y + 8, 22, 20);
/// Строка императора — под полосой «Сила державы».
const HUD_LINE: (f32, f32) = (14.0, 44.0);

const BACK: Color = Color::srgba(0.085, 0.075, 0.06, 0.97);
const FRAME: Color = Color::srgb(0.62, 0.48, 0.24);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
const TEXT: Color = Color::srgb(0.90, 0.86, 0.76);
const DIM: Color = Color::srgb(0.52, 0.48, 0.40);
const RED: Color = Color::srgb(0.92, 0.38, 0.30);
const GREEN: Color = Color::srgb(0.55, 0.85, 0.45);
const CARD: Color = Color::srgba(0.16, 0.13, 0.09, 1.0);
const BUTTON: Color = Color::srgba(0.22, 0.18, 0.12, 1.0);
const SEL: Color = Color::srgba(0.55, 0.40, 0.12, 0.55);

const ROWS_Y: i32 = 204;
const ROW_H: i32 = 24;
const BTN_Y: i32 = 486;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Nominate(bool),
    Vote(Vote),
    Answer(bool),
    Close,
}

#[derive(Clone, Debug)]
struct Hit {
    rect: IRect,
    act: Option<Act>,
    tip: String,
}

#[derive(Resource, Default)]
struct ElectHits(Vec<Hit>);

/// Итог последнего действия игрока в окне.
#[derive(Resource, Default)]
struct ElectUi {
    msg: String,
}

#[derive(Component)]
struct ElectContent;

#[derive(Component)]
struct HudLine;

pub struct ElectionsPlugin;

impl Plugin for ElectionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ElectHits>()
            .init_resource::<ElectUi>()
            .add_systems(Startup, spawn_elections_ui)
            .add_systems(
                Update,
                (
                    election_keys,
                    election_watch,
                    election_input,
                    rebuild_election,
                    update_hud_line,
                )
                    .chain()
                    .after(super::ui::ui_clicks),
            );
    }
}

fn spawn_elections_ui(mut commands: Commands) {
    let z = Z_WINDOW + 2.0 * WinKind::ALL.len() as f32 + 6.0;
    let root = commands
        .spawn((
            UiWindow {
                kind: WinKind::Election,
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
    for (x, y, sw, sh, c, dz) in [
        (-2.0, 2.0, w + 4.0, h + 4.0, FRAME, 0.0),
        (0.0, 0.0, w, h, BACK, 0.1),
    ] {
        commands.spawn((
            ChildOf(root),
            Sprite::from_color(c, Vec2::new(sw, sh)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(x, y, dz),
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
        ElectContent,
        Transform::from_xyz(0.0, 0.0, 0.5),
        Visibility::Inherited,
    ));
    commands.spawn((
        HudLine,
        BitmapText::new("", "arial_10")
            .color(GOLD)
            .shadow(Color::BLACK)
            .width(420.0),
        Transform::from_translation(
            virtual_to_world(Vec2::new(HUD_LINE.0, HUD_LINE.1))
                .extend(super::hud::Z_HUD_TEXT + 2.0),
        ),
    ));
}

// ---------------------------------------------------------------------------------------------
// имена и тексты
// ---------------------------------------------------------------------------------------------

fn kingdom_ru(data: &GameData, session: &Session, k: usize) -> String {
    session
        .setup(&data.world)
        .kingdoms
        .get(k)
        .map_or_else(|| "?".into(), |x| x.name.ru.clone())
}

fn hhmm(ms: u64) -> String {
    let m = ms.div_ceil(60_000);
    if m >= 60 {
        format!("{} ч {:02} мин", m / 60, m % 60)
    } else {
        format!("{m} мин")
    }
}

/// До следующих плановых выборов (игровые мс): пересчёты Силы до кратного `PowerShowElections`.
fn next_elections_ms(w: &SimWorld, t: &SimTables) -> u64 {
    let dt = crate::sim::diplomacy::DiplTables::from_sim(t);
    let n = w.diplomacy.power.recalcs;
    let k = dt.power_show_elections.max(1);
    let left = k - n % k; // n % k == 0 — выборы только что были (или старт): следующие через k
    let now = w.tick_time_ms();
    w.diplomacy.power.next_ms.saturating_sub(now) + (left as u64 - 1) * dt.power_recalc_ms
}

fn vote_ru(e: &Election, v: Option<Vote>, name: &dyn Fn(usize) -> String) -> (String, Color) {
    match v {
        Some(Vote::For(i)) => match e.kind {
            ElectionKind::Planned => (format!("за: {}", name(e.candidates[i as usize])), GREEN),
            ElectionKind::Claim => ("за".into(), GREEN),
        },
        Some(Vote::Against) => ("против".into(), RED),
        Some(Vote::Abstain) => ("воздерживается".into(), DIM),
        None => ("ждёт вашего голоса".into(), GOLD),
    }
}

fn score_tip(s: &VoteScore, like: i64) -> String {
    let parts: Vec<String> = s
        .parts_ru()
        .into_iter()
        .map(|(n, v)| format!("{n} {v:+}"))
        .collect();
    format!(
        "{} = {} ({})",
        if parts.is_empty() {
            "ничего".into()
        } else {
            parts.join(", ")
        },
        s.total(),
        if s.total() >= like {
            "нравится".to_string()
        } else {
            format!("не нравится: нужно {like}")
        }
    )
}

/// Итог выборов одной строкой (окно и журнал).
fn outcome_ru(e: &Election, p: Option<usize>, name: &dyn Fn(usize) -> String) -> String {
    let list = |v: &[usize]| v.iter().map(|&k| name(k)).collect::<Vec<_>>().join(", ");
    match &e.outcome {
        None => String::new(),
        Some(Outcome::NoWinner) => {
            "Ни один кандидат не набрал двух третей голосов: империя остаётся без императора."
                .into()
        }
        Some(Outcome::Crowned {
            emperor,
            loser,
            refused,
            wars,
        }) => {
            let crown = if Some(*emperor) == p {
                "Корона империи — наша! Мы — император.".to_string()
            } else {
                format!("Император — {}.", name(*emperor))
            };
            match loser {
                None => crown,
                Some(l) if !*refused => format!(
                    "{crown} {} признаёт императора.",
                    if Some(*l) == p {
                        "Мы".to_string()
                    } else {
                        name(*l)
                    }
                ),
                Some(l) => format!(
                    "{crown} {} не признаёт выборов и идёт войной на голосовавших против{}.",
                    if Some(*l) == p {
                        "Мы".to_string()
                    } else {
                        name(*l)
                    },
                    if wars.is_empty() {
                        String::new()
                    } else {
                        format!(": {}", list(wars))
                    }
                ),
            }
        }
        Some(Outcome::ClaimFailed { wars }) => format!(
            "Заявка отвергнута: единогласия нет. {}",
            if wars.is_empty() {
                "Войны никто не объявил.".to_string()
            } else {
                format!("Нам объявили войну: {}.", list(wars))
            }
        ),
    }
}

// ---------------------------------------------------------------------------------------------
// клавиши, наблюдение, щелчки
// ---------------------------------------------------------------------------------------------

fn election_keys(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut open: ResMut<OpenWindows>,
) {
    let (Some(tables), Some(mut world)) = (tables, world) else {
        return;
    };
    if !keys.just_pressed(KeyCode::KeyY) {
        return;
    }
    let shift = [KeyCode::ShiftLeft, KeyCode::ShiftRight];
    if keys.any_pressed(shift) || keys.any_just_pressed(shift) {
        // отладка и smoke: выборы сейчас, не дожидаясь третьего пересчёта Силы
        match world.start_election(&tables) {
            Ok(()) => info!("выборы: запущены вручную (Shift+Y)"),
            Err(e) => info!("выборы: не запущены — {}", e.text_ru()),
        }
        open.open(WinKind::Election);
    } else {
        open.toggle(WinKind::Election);
    }
}

/// Окно открывается само: выборы ждут игрока (новая стадия) или кончились; в консоль — ход выборов.
fn election_watch(
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    mut open: ResMut<OpenWindows>,
    mut seen: Local<(u32, Option<(u64, Stage)>)>,
) {
    let (Some(world), Some(data), Some(session)) = (world, data, session) else {
        return;
    };
    if !world.is_changed() {
        return;
    }
    let name = |k: usize| kingdom_ru(&data, &session, k);
    let p = world.player;
    if let Some(e) = &world.elections.current {
        let key = (e.started_ms, e.stage);
        if seen.1 != Some(key) {
            seen.1 = Some(key);
            info!(
                "выборы: {:?}, стадия {:?}; кандидаты {}; выборщики {}",
                e.kind,
                e.stage,
                e.candidates
                    .iter()
                    .map(|&k| name(k))
                    .collect::<Vec<_>>()
                    .join(", "),
                e.electors().map(name).collect::<Vec<_>>().join(", "),
            );
            open.open(WinKind::Election);
        }
    }
    if world.elections.finished != seen.0 {
        let first = seen.0 == 0 && seen.1.is_none() && world.elections.finished > 0;
        seen.0 = world.elections.finished;
        if let Some(e) = &world.elections.last
            && !first
        {
            info!(
                "выборы: итог — голоса {:?} из {}; {}",
                e.tally,
                e.ballots.len(),
                outcome_ru(e, p, &name)
            );
            open.open(WinKind::Election);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn election_input(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    hits: Res<ElectHits>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<ElectUi>,
) {
    if !buttons.just_pressed(MouseButton::Left) || !open.is_open(WinKind::Election) {
        return;
    }
    let (Some(tables), Some(mut world)) = (tables, world) else {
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
    let t: &SimTables = &tables;
    let r = match act {
        Act::Nominate(yes) => world.election_nominate(t, yes),
        Act::Vote(vote) => world.election_vote(t, vote),
        Act::Answer(recognize) => world.election_answer(t, recognize),
        Act::Close => {
            open.close(WinKind::Election);
            return;
        }
    };
    ui.msg = match r {
        Ok(()) => String::new(),
        Err(e) => e.text_ru(),
    };
    info!(
        "выборы: {act:?} → {}",
        if ui.msg.is_empty() {
            "принято"
        } else {
            &ui.msg
        }
    );
}

// ---------------------------------------------------------------------------------------------
// рисование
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
    fn text(
        &mut self,
        s: impl Into<String>,
        font: &str,
        c: Color,
        x: i32,
        y: i32,
        w: f32,
        a: Align,
    ) {
        self.commands.spawn((
            ChildOf(self.parent),
            BitmapText::new(s, font).color(c).align(a).width(w),
            Transform::from_xyz(x as f32, -y as f32, 0.6),
        ));
    }

    fn hit(&mut self, x: i32, y: i32, w: i32, h: i32, act: Option<Act>, tip: impl Into<String>) {
        self.hits.push(Hit {
            rect: IRect::new(WIN.x + x, WIN.y + y, w, h),
            act,
            tip: tip.into(),
        });
    }

    fn button(&mut self, x: i32, y: i32, w: i32, label: &str, act: Act, tip: &str) {
        self.fill(BUTTON, x, y, w, 22, 0.3);
        self.fill(FRAME, x, y + 21, w, 1, 0.35);
        self.text(label, "arial_10", GOLD, x, y + 6, w as f32, Align::Center);
        self.hit(x, y, w, 22, Some(act), tip);
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_election(
    mut commands: Commands,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    open: Res<OpenWindows>,
    ui: Res<ElectUi>,
    pointer: Res<UiPointer>,
    content: Option<Single<Entity, With<ElectContent>>>,
    mut hits: ResMut<ElectHits>,
    mut hint: Local<String>,
) {
    let (Some(tables), Some(world), Some(data), Some(session), Some(content)) =
        (tables, world, data, session, content)
    else {
        return;
    };
    if !open.is_open(WinKind::Election) {
        if !hits.0.is_empty() {
            hits.0.clear();
        }
        return;
    }
    let tip = pointer
        .cursor
        .and_then(|v| hits.0.iter().find(|h| h.rect.contains(v.x, v.y)))
        .map(|h| h.tip.clone())
        .unwrap_or_default();
    let tip_changed = *hint != tip;
    if !(open.is_changed() || world.is_changed() || ui.is_changed() || tip_changed) {
        return;
    }
    *hint = tip.clone();
    let t: &SimTables = &tables;
    let w: &SimWorld = &world;
    let root = *content;
    commands.entity(root).despawn_children();
    let mut pa = Paint {
        commands: &mut commands,
        parent: root,
        hits: Vec::new(),
    };
    let name = |k: usize| kingdom_ru(&data, &session, k);
    let p = w.player;
    let shown = w.elections.current.as_ref().or(w.elections.last.as_ref());
    match shown {
        Some(e) => draw_election(&mut pa, w, t, e, p, &name),
        None => draw_board(&mut pa, w, t, &name),
    }
    if !ui.msg.is_empty() {
        pa.text(&ui.msg, "arial_10", RED, 24, BTN_Y - 18, 650.0, Align::Left);
    }
    // подсказка под курсором — нижняя строка окна
    pa.fill(FRAME, 16, WIN.h - 34, WIN.w - 32, 1, 0.3);
    pa.text(tip, "arial_10", TEXT, 24, WIN.h - 26, 650.0, Align::Left);
    hits.0 = pa.hits;
}

/// Без выборов: император, срок, рейтинг Силы (сильнейшие 7 — кандидаты и выборщики ближайших выборов).
fn draw_board(pa: &mut Paint, w: &SimWorld, t: &SimTables, name: &dyn Fn(usize) -> String) {
    pa.text(
        "Выборы императора",
        "old_eng_18",
        GOLD,
        0,
        12,
        WIN.w as f32,
        Align::Center,
    );
    let head = match w.elections.emperor {
        Some(e) => format!(
            "Император — {}. Пока корона занята, плановых выборов нет; оспорить её можно заявкой из окна семьи (F5).",
            name(e)
        ),
        None => format!(
            "Императора нет. Ближайшие выборы — через {}: Сила держав пересчитывается раз в 30 минут, выборы — на каждом третьем пересчёте.",
            hhmm(next_elections_ms(w, t))
        ),
    };
    pa.text(head, "arial_10", TEXT, 24, 44, 650.0, Align::Left);
    pa.text(
        "Сила держав",
        "mon_cor_16",
        GOLD,
        24,
        92,
        300.0,
        Align::Left,
    );
    let ranking = w.power_ranking(t);
    for (i, &k) in ranking
        .iter()
        .take(CANDIDATES + PLANNED_ELECTORS)
        .enumerate()
    {
        let y = 120 + i as i32 * ROW_H;
        if Some(k) == w.player {
            pa.fill(SEL, 18, y - 3, 664, ROW_H - 2, 0.2);
        }
        let role = if i < CANDIDATES {
            "кандидат"
        } else {
            "выборщик"
        };
        pa.text(
            format!("{}. {}", i + 1, name(k)),
            "arial_10",
            TEXT,
            24,
            y + 2,
            300.0,
            Align::Left,
        );
        pa.text(
            w.power_board(t, k).to_string(),
            "arial_10",
            GOLD,
            330,
            y + 2,
            80.0,
            Align::Right,
        );
        pa.text(role, "arial_10", DIM, 440, y + 2, 200.0, Align::Left);
        pa.hit(18, y - 3, 664, ROW_H - 2, None, format!(
            "Сила {}: замки, население, золото ÷ 100, армия (рейтинг последнего пересчёта). Провинций: {}.",
            w.power_board(t, k),
            w.kingdoms[k].provinces.len()
        ));
    }
    pa.text(
        "Кандидаты — два сильнейших не-вассала, выборщики — пять следующих. Y — закрыть окно.",
        "arial_10",
        DIM,
        24,
        120 + 7 * ROW_H + 12,
        650.0,
        Align::Left,
    );
    pa.button(WIN.w / 2 - 90, BTN_Y, 180, "Закрыть", Act::Close, "");
}

fn draw_election(
    pa: &mut Paint,
    w: &SimWorld,
    t: &SimTables,
    e: &Election,
    p: Option<usize>,
    name: &dyn Fn(usize) -> String,
) {
    let et = ElectTables::from_sim(t);
    let n = e.ballots.len();
    let (title, rule) = match e.kind {
        ElectionKind::Planned => (
            "Выборы императора",
            format!(
                "Два кандидата, {n} выборщиков. Корона — тому, кто соберёт две трети голосов: {} из {n}.",
                e.needed()
            ),
        ),
        ElectionKind::Claim => (
            "Заявка на корону империи",
            format!("Решают {n} сильнейших держав, нужно единогласие: {n} из {n}."),
        ),
    };
    pa.text(
        title,
        "old_eng_18",
        GOLD,
        0,
        12,
        WIN.w as f32,
        Align::Center,
    );
    pa.text(rule, "arial_10", TEXT, 0, 40, WIN.w as f32, Align::Center);

    // кандидаты
    let nc = e.candidates.len().max(1) as i32;
    let cw = if nc == 1 { 360 } else { 316 };
    for (i, &c) in e.candidates.iter().enumerate() {
        let x = if nc == 1 {
            (WIN.w - cw) / 2
        } else {
            24 + i as i32 * (cw + 20)
        };
        let y = 62;
        pa.fill(
            if e.winner == Some(c) { SEL } else { CARD },
            x,
            y,
            cw,
            98,
            0.2,
        );
        pa.fill(FRAME, x, y + 97, cw, 1, 0.25);
        let you = if Some(c) == p { " (вы)" } else { "" };
        pa.text(
            format!("{}{you}", name(c)),
            "mon_cor_16",
            GOLD,
            x + 10,
            y + 8,
            (cw - 20) as f32,
            Align::Left,
        );
        pa.text(
            format!(
                "Сила {} · провинций {}",
                w.power_board(t, c),
                w.kingdoms[c].provinces.len()
            ),
            "arial_10",
            TEXT,
            x + 10,
            y + 34,
            (cw - 20) as f32,
            Align::Left,
        );
        let votes = e
            .ballots
            .iter()
            .filter(|b| b.vote == Some(Vote::For(i as u8)))
            .count();
        pa.text(
            format!("Голосов: {votes} из {}", e.needed()),
            "mon_cor_16",
            if votes >= e.needed() { GREEN } else { TEXT },
            x + 10,
            y + 52,
            (cw - 20) as f32,
            Align::Left,
        );
        let status = if e.winner == Some(c) {
            "Коронован императором"
        } else if e.stage == Stage::Nomination && Some(c) == p {
            "Решает, выдвигаться ли"
        } else if e.winner.is_some() {
            "Проиграл"
        } else {
            ""
        };
        pa.text(
            status,
            "arial_10",
            GOLD,
            x + 10,
            y + 78,
            (cw - 20) as f32,
            Align::Left,
        );
    }
    if !e.declined.is_empty() {
        let d: Vec<String> = e.declined.iter().map(|&k| name(k)).collect();
        pa.text(
            format!("Отказались от выдвижения: {}.", d.join(", ")),
            "arial_10",
            DIM,
            24,
            166,
            650.0,
            Align::Left,
        );
    }

    // выборщики
    let hy = ROWS_Y - 18;
    pa.text("Выборщик", "arial_10", DIM, 24, hy, 200.0, Align::Left);
    pa.text("Сила", "arial_10", DIM, 230, hy, 60.0, Align::Right);
    for (i, &c) in e.candidates.iter().enumerate() {
        pa.text(
            format!("очки: {}", name(c)),
            "arial_10",
            DIM,
            310 + i as i32 * 110,
            hy,
            105.0,
            Align::Left,
        );
    }
    pa.text("Голос", "arial_10", DIM, 530, hy, 150.0, Align::Left);
    for (r, b) in e.ballots.iter().enumerate() {
        let y = ROWS_Y + r as i32 * ROW_H;
        if Some(b.voter) == p {
            pa.fill(SEL, 18, y - 4, 664, ROW_H - 2, 0.2);
        }
        let you = if Some(b.voter) == p { " (вы)" } else { "" };
        pa.text(
            format!("{}{you}", name(b.voter)),
            "arial_10",
            TEXT,
            24,
            y + 2,
            200.0,
            Align::Left,
        );
        pa.text(
            w.power_board(t, b.voter).to_string(),
            "arial_10",
            TEXT,
            230,
            y + 2,
            60.0,
            Align::Right,
        );
        let mut tip = Vec::new();
        for (i, s) in b.scores.iter().enumerate() {
            let v = s.total();
            pa.text(
                v.to_string(),
                "mon_cor_14",
                if v >= et.like {
                    GREEN
                } else if v < 0 {
                    RED
                } else {
                    TEXT
                },
                310 + i as i32 * 110,
                y,
                40.0,
                Align::Left,
            );
            tip.push(format!(
                "{}: {}",
                name(e.candidates[i]),
                score_tip(s, et.like)
            ));
        }
        let (vs, vc) = vote_ru(e, b.vote, name);
        pa.text(vs, "arial_10", vc, 530, y + 2, 150.0, Align::Left);
        pa.hit(18, y - 4, 664, ROW_H - 2, None, tip.join(" · "));
    }
    let ly = ROWS_Y + CLAIM_ELECTORS as i32 * ROW_H + 4;
    pa.text(
        format!(
            "Голос отдают тому, кто нравится — от {} очков; если нравятся оба, решает перевес от {}, иначе воздерживаются.",
            et.like, et.decide
        ),
        "arial_10",
        DIM,
        24,
        ly,
        650.0,
        Align::Left,
    );

    // стадия и кнопки
    let you_ballot = p.and_then(|p| e.ballots.iter().find(|b| b.voter == p));
    let say = |pa: &mut Paint, s: String| {
        pa.text(s, "arial_10", GOLD, 24, BTN_Y - 36, 650.0, Align::Left);
    };
    match e.stage {
        Stage::Nomination if p.is_some_and(|p| e.candidates.contains(&p)) => {
            say(
                pa,
                "Мы среди двух сильнейших держав. Выдвигаемся на трон империи?".into(),
            );
            pa.button(
                24,
                BTN_Y,
                200,
                "Выдвинуться",
                Act::Nominate(true),
                "Бороться за корону: голосуют пять выборщиков.",
            );
            pa.button(
                236,
                BTN_Y,
                220,
                "Отказаться от выдвижения",
                Act::Nominate(false),
                "Нашим местом займётся следующая по Силе держава.",
            );
        }
        Stage::Voting if you_ballot.is_some_and(|b| b.vote.is_none()) => {
            say(pa, "Мы — выборщик. Чей стяг поддержим?".into());
            let b = you_ballot.unwrap();
            for (i, &c) in e.candidates.iter().enumerate() {
                let s = b.scores.get(i).copied().unwrap_or_default();
                pa.button(
                    24 + i as i32 * 212,
                    BTN_Y,
                    200,
                    &format!("За: {}", name(c)),
                    Act::Vote(Vote::For(i as u8)),
                    &format!(
                        "Отношения с ним +{}, с соперником −{}. Наши очки за него: {}",
                        crate::sim::diplomacy::DiplTables::from_sim(t).rel_vote_for,
                        crate::sim::diplomacy::DiplTables::from_sim(t).rel_vote_against,
                        score_tip(&s, et.like)
                    ),
                );
            }
            pa.button(
                24 + 2 * 212,
                BTN_Y,
                200,
                "Воздержаться",
                Act::Vote(Vote::Abstain),
                "Отношения не меняются.",
            );
        }
        Stage::Answer => {
            let emperor = e.winner.map(name).unwrap_or_default();
            let li = p
                .and_then(|p| e.candidates.iter().position(|&c| c == p))
                .unwrap_or(0);
            let against: Vec<String> = e.voted_against(li).into_iter().map(name).collect();
            say(
                pa,
                format!("{emperor} собирает две трети голосов. Признаём нового императора?"),
            );
            pa.button(
                24,
                BTN_Y,
                220,
                "Признать императора",
                Act::Answer(true),
                "Признать чужую корону — значит проиграть партию.",
            );
            pa.button(
                256,
                BTN_Y,
                220,
                "Отказаться и воевать",
                Act::Answer(false),
                &format!(
                    "Война со всеми, кто голосовал против нас: {}.",
                    if against.is_empty() {
                        "таких нет".to_string()
                    } else {
                        against.join(", ")
                    }
                ),
            );
        }
        Stage::Done => {
            say(pa, outcome_ru(e, p, name));
            pa.button(WIN.w / 2 - 90, BTN_Y, 180, "Закрыть", Act::Close, "");
        }
        _ => {
            say(pa, "Выборщики совещаются…".into());
        }
    }
}

/// Строка под «Силой державы»: император или срок выборов.
fn update_hud_line(
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    mut q: Query<&mut BitmapText, With<HudLine>>,
    mut last: Local<String>,
) {
    let (Some(tables), Some(world), Some(data), Some(session)) = (tables, world, data, session)
    else {
        return;
    };
    if !world.is_changed() {
        return;
    }
    let s = match world.elections.emperor {
        Some(e) if Some(e) == world.player => "Император — вы".to_string(),
        Some(e) => format!("Император — {}", kingdom_ru(&data, &session, e)),
        None if world.elections.current.is_some() => "Идут выборы императора · Y".into(),
        None => format!(
            "Выборы через {} · Y",
            hhmm(next_elections_ms(&world, &tables))
        ),
    };
    if *last != s {
        for mut t in &mut q {
            t.text.clone_from(&s);
        }
        *last = s;
    }
}
