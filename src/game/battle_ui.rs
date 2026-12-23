//! Бой на стратегической карте (Q15) поверх авторасчёта `crate::sim::battle*`.
//!
//! * **Панель боя** ([`WinKind::Battle`]) — открывается сама, когда выбранная армия вступает в бой (и по
//!   щелчку на вести о бое): две колонки сторон — держава, маршал, воины «сейчас / в начале», строка на
//!   каждый отряд (имя, люди, полоска морали 0…10 в цветах `morale.in2 [drawing]` — красный ≤ 2, оранжевый
//!   ≤ 5, жёлтый ≤ 8, зелёный — выше; состояние «бежит / сдался / перебит / ушёл»). Внизу — перевес
//!   сторон, у осады — запас города; кнопки своей стороны: «Подкрепления» (ближайшая свободная своя
//!   армия в радиусе `REINFORCE_RADIUS`), «Отступить» (выбранная армия; враг бьёт раз без ответа),
//!   «Штурм» (осада → штурм в любой момент).
//! * **Табличка исхода** ([`WinKind::BattleResult`]) — бой с участием игрока кончился: «Победа» /
//!   «Поражение», тип боя и провинция, длительность, по сторонам — воины в начале и в конце, потери,
//!   бежавшие и сдавшиеся отряды, опыт и повышения, Лекарь; судьбы маршалов; взятие города, грабёж,
//!   настроение провинции.
//! * **Вести** — короткие строки слева под верхней панелью (14 с): бой начался, маршал пал, исход.
//!   Щелчок — камера на бой и панель боя.
//! * **Бой на карте** — над схваткой скрещённые клинки (качаются) и полоска перевеса: доля живых воинов
//!   атакующего (красная) и защитника (синяя), пока бой идёт.
//! * **Shift+B** (с Ctrl — королю выданы отряды) — отладочный бой для смоука: у выбранной (или первой) своей армии встают мятежники
//!   (4 отряда), армия атакует их в открытом поле.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::army::{SelectedArmy, err_text, strat_of};
use super::court::KnightTablesRes;
use super::load::{GameData, Session};
use super::map::MapCam;
use super::sim::{SimTablesRes, SimWorldRes};
use super::strat::{StratRoot, Z_DEPTH, Z_OBJECT};
use super::text::{Align, BitmapText};
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind, Z_TOOLTIP, Z_WINDOW};
use crate::data::screens::IRect;
use crate::sim::SimWorld;
use crate::sim::army::{ArmyId, BattleId, BattleKind, Fate, RebelTag, Side};
use crate::sim::battle::{
    BattleReport, FState, Fight, Fighter, LeadChoice, MoraleLevels, Note, Src, other,
};
use crate::sim::court::KnightId;
use crate::view::strat::{depth, strat_local};
use crate::view::{Place, virtual_to_world};

/// Панель боя над панелью армии.
pub const BATTLE: IRect = IRect::new(214, 88, 596, 318);
const BATTLE_CLOSE: IRect = IRect::new(BATTLE.x + BATTLE.w - 28, BATTLE.y + 4, 24, 24);
/// Табличка исхода по центру.
pub const RESULT: IRect = IRect::new(272, 170, 480, 330);
const RESULT_CLOSE: IRect = IRect::new(RESULT.x + RESULT.w - 28, RESULT.y + 4, 24, 24);
/// Строк отрядов на сторону.
const ROWS: usize = 11;
const ROW_H: i32 = 17;
const COL_W: i32 = 284;
/// Ширина `sea.bmp` и высота шапки, которую он закрывает (до строк отрядов).
const SEA_BACK_W: f32 = 638.0;
const SEA_BACK_H: f32 = 72.0;
/// Сколько живёт весть, с реального времени.
const NEWS_SECS: f32 = 14.0;
const NEWS_MAX: usize = 5;
/// Под строкой имени провинции у курсора (верхний левый угол).
const NEWS_POS: (i32, i32) = (10, 122);
const NEWS_W: i32 = 420;
/// Сколько отрядов у мятежников отладочного боя (Shift+B).
const DEBUG_REBELS: u32 = 4;

const LIGHT: Color = Color::srgb(0.97, 0.95, 0.80);
const SOFT: Color = Color::srgb(0.70, 0.66, 0.56);
const GREY: Color = Color::srgb(0.50, 0.50, 0.50);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
const RED: Color = Color::srgb(0.95, 0.35, 0.25);
const GREEN: Color = Color::srgb(0.45, 0.90, 0.35);
const BACK: Color = Color::srgba(0.09, 0.08, 0.06, 0.94);
const EDGE: Color = Color::srgba(0.62, 0.50, 0.28, 1.0);
const BTN: Color = Color::srgba(0.18, 0.15, 0.10, 0.95);
const ATT: Color = Color::srgb(0.80, 0.18, 0.12);
const DEF: Color = Color::srgb(0.20, 0.38, 0.85);

/// Цвет полоски морали (`Misc/morale.in2 [drawing]`): terrible / low / average / high.
pub fn morale_color(m: i64, l: &MoraleLevels) -> Color {
    if m <= l.terrible {
        Color::srgb_u8(215, 50, 10)
    } else if m <= l.low {
        Color::srgb_u8(240, 170, 15)
    } else if m <= l.average {
        Color::srgb_u8(200, 210, 10)
    } else {
        Color::srgb_u8(10, 220, 30)
    }
}

/// Тип боя по-русски.
pub fn kind_ru(k: BattleKind) -> &'static str {
    match k {
        BattleKind::OpenField => "Бой в поле",
        BattleKind::Plunder => "Бой за грабёж",
        BattleKind::TownAssault => "Штурм города",
        BattleKind::Siege => "Осада",
        BattleKind::RiverCross => "Бой на переправе",
        BattleKind::CampAssault => "Нападение на лагерь",
        BattleKind::FortifiedCampAssault => "Штурм укреплённого лагеря",
        BattleKind::Sea => "Морской бой",
    }
}

/// Заголовок идущего боя: бой с осаждающими у стен — «Снятие осады» (`battle_titles.txt [break siege]`).
pub fn title_ru(w: &SimWorld, b: &crate::sim::army::Battle) -> &'static str {
    title_of(b.kind, w.siege_sally(b.id))
}

fn title_of(k: BattleKind, sally: bool) -> &'static str {
    if sally { "Снятие осады" } else { kind_ru(k) }
}

fn fate_ru(f: Fate, king: bool) -> &'static str {
    match (f, king) {
        (Fate::Survives, _) => "уцелел",
        (Fate::Killed, true) => "король пал в бою",
        (Fate::Killed, false) => "пал в бою",
        (Fate::Captured, true) => "король в плену",
        (Fate::Captured, false) => "в плену",
    }
}

pub(super) fn state_ru(x: &Fighter) -> &'static str {
    match x.state {
        FState::Fighting if x.routed() => "бежит",
        FState::Fighting => "",
        FState::Fled => "бежит",
        FState::Surrendered => "сдался",
        FState::Dead => "перебит",
        FState::Left => "ушёл",
    }
}

/// Какую сторону боя держит держава `k` (по армиям боя и державам сторон).
fn side_of(w: &SimWorld, bid: BattleId, k: usize) -> Option<Side> {
    let b = w.armies.battles.get(&bid)?;
    let mine = |ids: &[ArmyId]| {
        ids.iter()
            .any(|a| w.armies.get(*a).is_some_and(|x| x.owner == Some(k)))
    };
    if b.attacker_kingdom == Some(k) || mine(&b.attackers) {
        Some(Side::Attacker)
    } else if b.defender_kingdom == Some(k) || mine(&b.defenders) {
        Some(Side::Defender)
    } else {
        None
    }
}

/// Строки таблички исхода (для окна и тестов): заголовок и строки по сторонам.
pub fn report_lines(
    r: &BattleReport,
    player: Option<usize>,
    kingdom_name: &dyn Fn(Option<usize>, bool) -> String,
    marshal_name: &dyn Fn(usize, KnightId) -> String,
) -> (String, Vec<String>, [Vec<String>; 2]) {
    let mine = [0, 1]
        .into_iter()
        .find(|&i| player.is_some() && r.sides[i].kingdom == player);
    let win_i = crate::sim::battle::side_index(r.winner);
    let title = match mine {
        Some(i) if i == win_i => "Победа!".to_owned(),
        Some(_) => "Поражение".to_owned(),
        None => "Бой окончен".to_owned(),
    };
    let mut head = vec![format!(
        "{}. Длился {} с. Победил: {}.",
        title_of(r.kind, r.sally),
        r.secs,
        kingdom_name(r.sides[win_i].kingdom, r.sides[win_i].rebels)
    )];
    if r.conquered {
        head.push("Город взят — взятие власти.".into());
    }
    if r.plundered {
        head.push("Земли разграблены.".into());
    }
    if r.happiness != 0 {
        head.push(format!(
            "Настроение провинции: {}{}.",
            if r.happiness > 0 { "+" } else { "" },
            r.happiness
        ));
    }
    let sides = [0, 1].map(|i| {
        let s = &r.sides[i];
        let mut v = vec![
            kingdom_name(s.kingdom, s.rebels),
            format!("Воинов: {} → {}", s.men_start, s.men_end),
            format!("Потери: {}", s.killed),
        ];
        if s.fled > 0 || s.surrendered > 0 {
            v.push(format!("Бежало: {}, сдалось: {}", s.fled, s.surrendered));
        }
        if s.xp > 0 {
            v.push(if s.promoted > 0 {
                format!("Опыт: +{} (повышено: {})", s.xp, s.promoted)
            } else {
                format!("Опыт: +{}", s.xp)
            });
        }
        if s.healed > 0 {
            v.push(format!("Лекарь вернул: {}", s.healed));
        }
        for &(k, m, fate, king) in &s.marshals {
            v.push(format!("{} — {}", marshal_name(k, m), fate_ru(fate, king)));
        }
        v
    });
    (title, head, sides)
}

// ---------------------------------------------------------------------------------------------
// ресурсы и компоненты
// ---------------------------------------------------------------------------------------------

/// Какой бой показывает панель.
#[derive(Resource, Default, Debug)]
pub struct BattleView {
    pub battle: Option<BattleId>,
    pub msg: String,
}

/// Табличка исхода: какой отчёт показан.
#[derive(Resource, Default, Debug)]
pub struct ResultView {
    pub report: Option<BattleReport>,
}

/// Весть о бое.
#[derive(Debug, Clone)]
struct News {
    text: String,
    color: Color,
    born: f32,
    battle: Option<BattleId>,
    pos: [i64; 2],
}

#[derive(Resource, Default)]
struct BattleNews {
    items: Vec<News>,
    /// Бои игрока, о которых уже сказано, и сколько заметок каждого прочитано.
    known: BTreeMap<BattleId, usize>,
    /// Последний прочитанный отчёт (`Combat::next_report`).
    seen_report: u64,
    /// Имена маршалов боёв игрока (павшие уходят из двора — имя нужно табличке).
    names: BTreeMap<(usize, KnightId), String>,
    /// Отряды боёв игрока, бегущие сейчас (журнал консоли: бегство временное, Q31).
    routed: BTreeSet<(BattleId, usize)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Reinforce,
    Retreat,
    Assault,
    /// Вылазка гарнизона (Q17).
    Sally,
    CloseResult,
}

#[derive(Clone, Debug)]
struct Hit {
    rect: IRect,
    act: Act,
}

#[derive(Resource, Default)]
struct BattleHits {
    panel: Vec<Hit>,
    result: Vec<Hit>,
}

#[derive(Component)]
struct PanelContent;

#[derive(Component)]
struct ResultContent;

#[derive(Component)]
struct NewsRoot;

/// Знак боя на карте.
#[derive(Component)]
struct BattleMark(BattleId);

#[derive(Component)]
struct MarkBar(Side);

#[derive(Component)]
struct MarkBlade(f32);

pub struct BattleUiPlugin;

impl Plugin for BattleUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BattleView>()
            .init_resource::<ResultView>()
            .init_resource::<BattleNews>()
            .init_resource::<BattleHits>()
            .add_systems(Startup, spawn_windows)
            .add_systems(
                Update,
                (
                    debug_battle,
                    follow_battles,
                    battle_input,
                    rebuild_panel,
                    rebuild_result,
                    draw_news,
                    sync_marks,
                )
                    .chain()
                    .after(super::army_ui::ArmyUiSet),
            );
    }
}

// ---------------------------------------------------------------------------------------------
// окна
// ---------------------------------------------------------------------------------------------

fn spawn_windows(mut commands: Commands) {
    for (kind, rect, close, i) in [
        (WinKind::Battle, BATTLE, BATTLE_CLOSE, 0.0),
        (WinKind::BattleResult, RESULT, RESULT_CLOSE, 1.0),
    ] {
        let z = Z_WINDOW + 2.0 * WinKind::ALL.len() as f32 + 4.0 + i * 2.0;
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
        // рамка и тёмный фон
        for (x, y, w, h, c, zz) in [
            (-2, -2, rect.w + 4, rect.h + 4, EDGE, 0.0),
            (0, 0, rect.w, rect.h, BACK, 0.05),
        ] {
            commands.spawn((
                ChildOf(root),
                Sprite::from_color(c, Vec2::new(w as f32, h as f32)),
                Anchor::TOP_LEFT,
                Transform::from_xyz(x as f32, -y as f32, zz),
            ));
        }
        // крестик закрытия
        commands.spawn((
            ChildOf(root),
            BitmapText::new("×", "mon_cor_18")
                .color(LIGHT)
                .shadow(Color::BLACK)
                .align(Align::Center)
                .width(24.0),
            Transform::from_xyz((rect.w - 28) as f32, -6.0, 0.6),
        ));
        let content = commands
            .spawn((
                ChildOf(root),
                Transform::from_xyz(0.0, 0.0, 0.1),
                Visibility::Inherited,
            ))
            .id();
        if kind == WinKind::Battle {
            commands.entity(content).insert(PanelContent);
        } else {
            commands.entity(content).insert(ResultContent);
        }
    }
    commands.spawn((
        NewsRoot,
        super::screen::At(Place::TopLeft),
        Transform::from_translation(
            virtual_to_world(Vec2::new(NEWS_POS.0 as f32, NEWS_POS.1 as f32))
                .extend(Z_TOOLTIP - 2.0),
        ),
        Visibility::Inherited,
    ));
}

struct Paint<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    parent: Entity,
    origin: (i32, i32),
    hits: Vec<Hit>,
    /// Заливок уже положено: каждая следующая — чуть ближе, иначе порядок слоёв случайный.
    fills: u32,
}

impl Paint<'_, '_, '_> {
    fn fill(&mut self, color: Color, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.commands.spawn((
            ChildOf(self.parent),
            Sprite::from_color(color, Vec2::new(w as f32, h as f32)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(x as f32, -y as f32, 0.2 + self.fills as f32 * 1e-4),
        ));
        self.fills += 1;
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        x: i32,
        y: i32,
        width: f32,
        align: Align,
    ) {
        self.commands.spawn((
            ChildOf(self.parent),
            BitmapText::new(s, font)
                .color(color)
                .align(align)
                .shadow(Color::BLACK)
                .width(width),
            Transform::from_xyz(x as f32, -y as f32, 0.5),
        ));
    }

    /// Фон шапки морского боя: два корабля борт о борт, `World battle/backs/sea.bmp` (638×93) — по центру,
    /// без нижних рядов, приглушён под текст (Q30).
    fn sea_back(&mut self, assets: &AssetServer) {
        let size = Vec2::new(BATTLE.w as f32, SEA_BACK_H);
        let left = (SEA_BACK_W - size.x) / 2.0;
        self.commands.spawn((
            ChildOf(self.parent),
            Sprite {
                image: assets.load("ui/battle/sea.png"),
                rect: Some(Rect::new(left, 0.0, left + size.x, size.y)),
                color: Color::srgb(0.6, 0.6, 0.6),
                ..default()
            },
            Anchor::TOP_LEFT,
            Transform::from_xyz(0.0, 0.0, 0.1),
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, label: &str, x: i32, y: i32, w: i32, enabled: bool, act: Act) {
        self.fill(EDGE, x - 1, y - 1, w + 2, 26);
        self.fill(BTN, x, y, w, 24);
        self.text(
            label,
            "mon_cor_14",
            if enabled { LIGHT } else { GREY },
            x,
            y + 5,
            w as f32,
            Align::Center,
        );
        if enabled {
            self.hits.push(Hit {
                rect: IRect::new(self.origin.0 + x, self.origin.1 + y, w, 24),
                act,
            });
        }
    }
}

fn kingdom_name(data: &GameData, session: &Session, k: Option<usize>, rebels: bool) -> String {
    match k {
        Some(k) if !rebels => session
            .setup(&data.world)
            .kingdoms
            .get(k)
            .map_or_else(|| "?".into(), |x| x.name.ru.clone()),
        _ => "Мятежники".into(),
    }
}

fn province_name(data: &GameData, p: crate::data::politmap::ProvinceId) -> String {
    data.world
        .province(p)
        .map_or_else(|| "?".into(), |x| x.name.ru.clone())
}

/// Строка бойца в колонке стороны.
pub fn fighter_label(t: &crate::sim::SimTables, x: &Fighter) -> String {
    let name = &t.army.def(x.unit).name;
    match x.src {
        Src::Guard(_) => format!("Гвардия: {name}"),
        Src::Garrison(..) => format!("Гарнизон: {name}"),
        Src::TownGuard => "Стража замка".into(),
        Src::Tower(_) => "Башня".into(),
        _ => name.clone(),
    }
}

// ---------------------------------------------------------------------------------------------
// отладочный бой, слежение, вести
// ---------------------------------------------------------------------------------------------

/// Shift+B: мятежники у своей армии и бой с ними (смоук Q15); с Ctrl — королю выданы отряды, силы равны (Q31).
#[allow(clippy::too_many_arguments)]
fn debug_battle(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut selected: ResMut<SelectedArmy>,
    mut view: ResMut<BattleView>,
    mut open: ResMut<OpenWindows>,
    mut cam: ResMut<MapCam>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    // Alt+Shift+B — морской бой (`ship::debug_sea_battle`)
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if !(shift && !alt && keys.just_pressed(KeyCode::KeyB)) {
        return;
    }
    let (Some(tables), Some(mut world)) = (tables, world) else {
        return;
    };
    let Some(k) = world.player else { return };
    let own = selected
        .0
        .filter(|id| {
            world
                .armies
                .get(*id)
                .is_some_and(|a| a.owner == Some(k) && a.in_battle().is_none())
        })
        .or_else(|| {
            world
                .armies
                .of_kingdom(k)
                .find(|a| a.in_battle().is_none() && a.pos != [0, 0])
                .map(|a| a.id)
        });
    let Some(id) = own else {
        view.msg = "Нет свободной армии для отладочного боя.".into();
        return;
    };
    let w = &mut world.0;
    let (prov, pos) = {
        let a = w.armies.get(id).unwrap();
        (a.province, a.pos)
    };
    let tag = RebelTag {
        against: k,
        loyalist: false,
        famous: false,
        patron: None,
    };
    let even = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if even {
        super::battle_view::debug_squads(w, &tables, id);
    }
    let n = if even { 6 } else { DEBUG_REBELS };
    let Some(r) = w.spawn_rebel_army(&tables, prov, n, tag) else {
        view.msg = "Мятежники не встали (нет отрядов края).".into();
        return;
    };
    if let Some(x) = w.armies.armies.get_mut(&r) {
        x.pos = [pos[0] + 60 * crate::sim::army::MPX, pos[1]];
    }
    w.combat.rules.live = true;
    match w.request_battle(&tables, BattleKind::OpenField, prov, vec![id], vec![r]) {
        Ok(bid) => {
            info!("бой Q15: отладочный бой {bid} — армия {id} против мятежников {r}");
            selected.0 = Some(id);
            view.battle = Some(bid);
            view.msg.clear();
            open.open(WinKind::Army);
            open.open(WinKind::Battle);
            cam.0.center_on(strat_of(pos));
        }
        Err(e) => view.msg = err_text(&e),
    }
}

/// Панель — за боем выбранной армии; вести о боях игрока; табличка исхода.
#[allow(clippy::too_many_arguments)]
fn follow_battles(
    time: Res<Time>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    kt: Option<Res<KnightTablesRes>>,
    selected: Res<SelectedArmy>,
    mut view: ResMut<BattleView>,
    mut result: ResMut<ResultView>,
    mut news: ResMut<BattleNews>,
    mut open: ResMut<OpenWindows>,
    mut auto_opened: Local<Option<BattleId>>,
) {
    let (Some(world), Some(data), Some(session), Some(kt)) = (world, data, session, kt) else {
        return;
    };
    let w = &world.0;
    let now = time.elapsed_secs();
    // выбранная армия в бою — панель боя (раз на бой: закрытую сам не открываю);
    // свиток «I'll Lead» отвечает первым, панель — только для «Наблюдать» (Q16); у морского боя свитка нет
    if let Some(bid) = selected
        .0
        .and_then(|id| w.armies.get(id))
        .and_then(|a| a.in_battle())
        && *auto_opened != Some(bid)
        && (w.combat.lead.get(&bid) == Some(&LeadChoice::Watch)
            || w.armies
                .battles
                .get(&bid)
                .is_some_and(|b| b.kind.auto_only()))
    {
        *auto_opened = Some(bid);
        view.battle = Some(bid);
        view.msg.clear();
        open.open(WinKind::Battle);
    }
    if view
        .battle
        .is_some_and(|b| !w.armies.battles.contains_key(&b))
    {
        view.battle = None;
        open.close(WinKind::Battle);
    }
    let Some(k) = w.player else { return };
    // бои игрока: начало, имена маршалов, заметки хода
    let mut fresh = Vec::new();
    for (&bid, b) in &w.armies.battles {
        let Some(side) = side_of(w, bid, k) else {
            continue;
        };
        for &a in b.attackers.iter().chain(&b.defenders) {
            if let Some(x) = w.armies.get(a)
                && let (Some(kk), Some(m)) = (x.owner, x.marshal)
                && let Some(kn) = w.kingdoms[kk].court.get(m)
            {
                news.names
                    .entry((kk, m))
                    .or_insert_with(|| kt.full_name(kn));
            }
        }
        let read = news.known.get(&bid).copied();
        let notes = w.combat.fights.get(&bid).map_or(0, |f| f.notes.len());
        if read.is_none() {
            let enemy = match other(side) {
                Side::Attacker => b.attacker_kingdom,
                Side::Defender => b.defender_kingdom,
            };
            let rebels = b
                .attackers
                .iter()
                .chain(&b.defenders)
                .any(|a| w.armies.get(*a).is_some_and(|x| x.rebel.is_some()));
            let foe = kingdom_name(
                &data,
                &session,
                enemy,
                rebels && enemy.is_none_or(|e| e == k),
            );
            let text = format!(
                "{}: {} — против: {}",
                kind_ru(b.kind),
                province_name(&data, b.province),
                foe
            );
            info!("бой Q15: начался {bid} — {text}");
            fresh.push(News {
                text,
                color: GOLD,
                born: now,
                battle: Some(bid),
                pos: b.pos,
            });
        }
        if let Some(f) = w.combat.fights.get(&bid) {
            for (i, x) in f.fighters.iter().enumerate() {
                let was = news.routed.contains(&(bid, i));
                if x.routed() != was {
                    let what = match (was, x.state) {
                        (false, _) => "бежит",
                        (_, FState::Fighting) => "снова в строю",
                        _ => "выбыл",
                    };
                    let ours = if x.side == side { "наш" } else { "чужой" };
                    info!(
                        "бой Q31: {bid}, {ours} отряд {i} — {what} на {}-й с; бойцов {}, мораль {}",
                        f.round,
                        x.men,
                        x.morale
                    );
                    if was {
                        news.routed.remove(&(bid, i));
                    } else {
                        news.routed.insert((bid, i));
                    }
                }
            }
            for (at, n) in f.notes.iter().skip(read.unwrap_or(0)) {
                // подмога меняет расклад молча: без строки её видно лишь по «воинов N» в исходе (Q33)
                if let Note::Reinforced { side: s, army } = n {
                    let x = w.armies.get(*army);
                    info!(
                        "бой Q33: {bid}, {} подмога на {at}-й с — армия {army}, бойцов {}",
                        if *s == side { "наша" } else { "чужая" },
                        x.map_or(0, |x| x.men())
                    );
                }
                if let Note::MarshalFell {
                    side: s,
                    army: _,
                    fate,
                    king,
                } = n
                {
                    let ours = *s == side;
                    let text = format!(
                        "{}: {} — {}",
                        if ours {
                            "Наш маршал"
                        } else {
                            "Маршал врага"
                        },
                        province_name(&data, b.province),
                        fate_ru(*fate, *king)
                    );
                    fresh.push(News {
                        text,
                        color: if ours { RED } else { GREEN },
                        born: now,
                        battle: Some(bid),
                        pos: b.pos,
                    });
                }
            }
        }
        news.known.insert(bid, notes);
    }
    let alive: BTreeSet<BattleId> = w.armies.battles.keys().copied().collect();
    news.known.retain(|b, _| alive.contains(b));
    news.routed.retain(|(b, _)| alive.contains(b));
    // новые отчёты
    if w.combat.next_report > news.seen_report {
        let new = (w.combat.next_report - news.seen_report) as usize;
        news.seen_report = w.combat.next_report;
        let reports = &w.combat.reports;
        for r in reports.iter().skip(reports.len().saturating_sub(new)) {
            let Some(i) = [0, 1].into_iter().find(|&i| r.sides[i].kingdom == Some(k)) else {
                continue;
            };
            let won = crate::sim::battle::side_index(r.winner) == i;
            let text = format!(
                "{} — {}: {}",
                if won {
                    "Победа"
                } else {
                    "Поражение"
                },
                province_name(&data, r.province),
                title_of(r.kind, r.sally)
            );
            info!(
                "бой Q15: исход {} — {text}; воинов {}→{} против {}→{}, {} с",
                r.battle,
                r.sides[i].men_start,
                r.sides[i].men_end,
                r.sides[1 - i].men_start,
                r.sides[1 - i].men_end,
                r.secs
            );
            fresh.push(News {
                text,
                color: if won { GREEN } else { RED },
                born: now,
                battle: None,
                pos: [0, 0],
            });
            result.report = Some(r.clone());
            open.open(WinKind::BattleResult);
        }
    }
    news.items.extend(fresh);
    news.items.retain(|n| now - n.born < NEWS_SECS);
    let extra = news.items.len().saturating_sub(NEWS_MAX);
    news.items.drain(..extra);
}

// ---------------------------------------------------------------------------------------------
// ввод
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn battle_input(
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    selected: Res<SelectedArmy>,
    hits: Res<BattleHits>,
    news: Res<BattleNews>,
    time: Res<Time>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut view: ResMut<BattleView>,
    mut result: ResMut<ResultView>,
    mut open: ResMut<OpenWindows>,
    mut cam: ResMut<MapCam>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let (Some(v), Some(tables), Some(mut world)) = (pointer.at(Place::Center), tables, world)
    else {
        return;
    };
    let (x, y) = (v.x, v.y);
    if open.is_open(WinKind::BattleResult)
        && let Some(h) = hits.result.iter().find(|h| h.rect.contains(x, y))
        && h.act == Act::CloseResult
    {
        result.report = None;
        open.close(WinKind::BattleResult);
        return;
    }
    if !open.is_open(WinKind::BattleResult) && result.report.is_some() {
        result.report = None;
    }
    if open.is_open(WinKind::Battle)
        && let Some(h) = hits.panel.iter().find(|h| h.rect.contains(x, y))
        && let Some(bid) = view.battle
    {
        let w = &mut world.0;
        let Some(k) = w.player else { return };
        view.msg = match h.act {
            Act::Reinforce => match w.reinforcements_for(bid, k).first().copied() {
                Some(a) => match w.battle_reinforce(&tables, bid, a) {
                    Ok(()) => "Подкрепление идёт к бою.".into(),
                    Err(e) => err_text(&e),
                },
                None => "Свободных армий рядом нет.".into(),
            },
            Act::Retreat => {
                let mine = selected.0.filter(|id| {
                    w.armies
                        .get(*id)
                        .is_some_and(|a| a.owner == Some(k) && a.in_battle() == Some(bid))
                });
                let mine = mine.or_else(|| {
                    w.armies
                        .of_kingdom(k)
                        .find(|a| a.in_battle() == Some(bid) && !w.is_leaving(a.id))
                        .map(|a| a.id)
                });
                match mine.map(|a| w.battle_retreat(&tables, a)) {
                    Some(Ok(())) => "Армия отступает.".into(),
                    Some(Err(e)) => err_text(&e),
                    None => "Наших армий в бою нет.".into(),
                }
            }
            Act::Assault => match w.assault_siege(&tables, bid) {
                Ok(()) => "Штурм!".into(),
                Err(e) => err_text(&e),
            },
            Act::Sally => match w.sally_siege(&tables, bid) {
                Ok(()) => "Вылазка!".into(),
                Err(e) => err_text(&e),
            },
            Act::CloseResult => String::new(),
        };
        return;
    }
    // щелчок по вести — камера на бой и панель (под боевой сценой вести не кликаются)
    if scene.is_some_and(|s| s.battle.is_some()) {
        return;
    }
    let now = time.elapsed_secs();
    for (i, n) in news.items.iter().enumerate() {
        let r = IRect::new(NEWS_POS.0, NEWS_POS.1 + i as i32 * 18, NEWS_W, 17);
        if r.contains(x, y)
            && now - n.born < NEWS_SECS
            && let Some(bid) = n.battle
            && world.armies.battles.contains_key(&bid)
        {
            view.battle = Some(bid);
            open.open(WinKind::Battle);
            cam.0.center_on(strat_of(n.pos));
            return;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// панель боя
// ---------------------------------------------------------------------------------------------

/// Что видно на панели боя: бой, раунд, воины сторон, запас осады, строка итога и армии,
/// осадные работы Q17 (тип боя и строка стен).
type PanelSig = (BattleId, u32, u32, u32, i64, usize, BattleKind, String);

#[allow(clippy::too_many_arguments)]
fn rebuild_panel(
    mut commands: Commands,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    news: Res<BattleNews>,
    open: Res<OpenWindows>,
    view: Res<BattleView>,
    assets: Res<AssetServer>,
    content: Option<Single<Entity, With<PanelContent>>>,
    mut hits: ResMut<BattleHits>,
    mut last: Local<Option<PanelSig>>,
) {
    let (Some(tables), Some(world), Some(data), Some(session), Some(content)) =
        (tables, world, data, session, content)
    else {
        return;
    };
    let root = *content;
    let w = &world.0;
    let b = view.battle.and_then(|b| w.armies.battles.get(&b));
    let (true, Some(b)) = (open.is_open(WinKind::Battle), b) else {
        if last.is_some() {
            *last = None;
            hits.panel.clear();
            commands.entity(root).despawn_children();
        }
        return;
    };
    let f = w.combat.fights.get(&b.id);
    let supply = b.siege.as_ref().map_or(0, |s| s.supply);
    let works = super::siege_ui::panel_works(&tables.0, w, b.id);
    let sig = (
        b.id,
        f.map_or(0, |f| f.round),
        f.map_or(0, |f| f.side_men(Side::Attacker)),
        f.map_or(0, |f| f.side_men(Side::Defender)),
        supply / 100,
        view.msg.len() + b.attackers.len() * 31 + b.defenders.len() * 7,
        b.kind,
        works.clone(),
    );
    if last.as_ref() == Some(&sig) && !open.is_changed() && !view.is_changed() {
        return;
    }
    *last = Some(sig);
    commands.entity(root).despawn_children();
    let t = &tables.0;
    let mut p = Paint {
        commands: &mut commands,
        parent: root,
        origin: (BATTLE.x, BATTLE.y),
        hits: Vec::new(),
        fills: 0,
    };
    if b.kind == BattleKind::Sea {
        p.sea_back(&assets);
    }
    let secs = w.battle_secs(b.id);
    p.text(
        format!("{} — {}", title_ru(w, b), province_name(&data, b.province)),
        "mon_cor_18",
        GOLD,
        12,
        8,
        (BATTLE.w - 60) as f32,
        Align::Left,
    );
    let round = f.map_or_else(|| "ожидание".to_owned(), |f| format!("раунд {}", f.round));
    p.text(
        format!("{round} · {secs} с"),
        "arial_10",
        SOFT,
        BATTLE.w - 200,
        12,
        160.0,
        Align::Right,
    );
    let player = w.player;
    let mine = player.and_then(|k| side_of(w, b.id, k));
    let levels = &t.battle.levels;
    // осадные работы (Q17) — две строки под отрядами
    let max_rows = if works.is_empty() { ROWS } else { ROWS - 2 };
    for side in [Side::Attacker, Side::Defender] {
        let x0 = if side == Side::Attacker {
            10
        } else {
            20 + COL_W
        };
        let ids = match side {
            Side::Attacker => &b.attackers,
            Side::Defender => &b.defenders,
        };
        let kingdom = match side {
            Side::Attacker => b.attacker_kingdom,
            Side::Defender => b.defender_kingdom,
        };
        let rebels = ids
            .iter()
            .any(|a| w.armies.get(*a).is_some_and(|x| x.rebel.is_some()));
        // Q17: в гонке осады боя нет — люди армий стороны (и гарнизона у защитника)
        let (now_men, start_men) = f.map_or_else(
            || {
                let mut men: u32 = ids
                    .iter()
                    .filter_map(|a| w.armies.get(*a))
                    .map(|a| a.men())
                    .sum();
                if side == Side::Defender && b.garrison {
                    men += w
                        .armies
                        .garrison(b.province)
                        .map_or(0, |g| g.squads.iter().map(|s| s.men).sum());
                }
                (men, men)
            },
            |f| (f.side_men(side), f.side_start(side)),
        );
        let head = format!(
            "{}{}",
            kingdom_name(&data, &session, kingdom, rebels),
            if side == Side::Attacker {
                " (нападает)"
            } else {
                " (защищается)"
            }
        );
        p.fill(
            if side == Side::Attacker { ATT } else { DEF },
            x0,
            34,
            4,
            34,
        );
        p.text(
            head,
            "mon_cor_14",
            if mine == Some(side) { GOLD } else { LIGHT },
            x0 + 8,
            34,
            (COL_W - 8) as f32,
            Align::Left,
        );
        // маршалы стороны
        let marshals: Vec<String> = f
            .map(|f| {
                f.armies
                    .iter()
                    .filter(|a| a.side == side)
                    .filter_map(|a| {
                        let (k, m) = (a.kingdom?, a.marshal?);
                        let name = news
                            .names
                            .get(&(k, m))
                            .cloned()
                            .unwrap_or_else(|| "маршал".into());
                        Some(match a.fate {
                            Some(fate) => format!("{name} — {}", fate_ru(fate, a.king)),
                            None => name,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        p.text(
            format!(
                "Воинов: {now_men} / {start_men}{}",
                if marshals.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", marshals.join(", "))
                }
            ),
            "arial_10",
            SOFT,
            x0 + 8,
            52,
            (COL_W - 8) as f32,
            Align::Left,
        );
        let Some(f) = f else { continue };
        let rows: Vec<&Fighter> = f.fighters.iter().filter(|x| x.side == side).collect();
        for (i, x) in rows.iter().take(max_rows).enumerate() {
            row(&mut p, t, levels, x, x0, 74 + i as i32 * ROW_H);
        }
        if rows.len() > max_rows {
            p.text(
                format!("… ещё {}", rows.len() - max_rows),
                "arial_10",
                SOFT,
                x0 + 8,
                74 + max_rows as i32 * ROW_H,
                120.0,
                Align::Left,
            );
        }
    }
    // перевес сторон или запас осады — между строкой «… ещё N» и кнопками (BATTLE.h − 34)
    let bar_y = 74 + max_rows as i32 * ROW_H + 13;
    let bw = BATTLE.w - 20;
    if let Some(s) = b.siege.as_ref() {
        let eta = match w.siege_eta_ms(b.id) {
            Some(ms) if !s.starving && s.step > 0 => {
                format!(" · голод через {}", super::siege_ui::mm_ss(ms))
            }
            _ => String::new(),
        };
        p.text(
            format!(
                "Запас осаждённого города: {}{}{eta}",
                s.supply.max(0) / 100,
                if s.starving { " — голод!" } else { "" }
            ),
            "mon_cor_14",
            if s.starving { RED } else { LIGHT },
            10,
            bar_y - 2,
            bw as f32,
            Align::Left,
        );
    } else if let Some(f) = f {
        let (a, d) = (f.side_men(Side::Attacker), f.side_men(Side::Defender));
        let aw = if a + d > 0 {
            (a as i64 * bw as i64 / (a + d) as i64) as i32
        } else {
            bw / 2
        };
        p.fill(Color::BLACK, 9, bar_y - 1, bw + 2, 10);
        p.fill(ATT, 10, bar_y, aw, 8);
        p.fill(DEF, 10 + aw, bar_y, bw - aw, 8);
    }
    if !works.is_empty() {
        p.text(
            works,
            "arial_10",
            SOFT,
            10,
            bar_y + 16,
            bw as f32,
            Align::Left,
        );
    }
    // кнопки своей стороны
    let by = BATTLE.h - 34;
    if let (Some(side), Some(k)) = (mine, player) {
        let n = w.reinforcements_for(b.id, k).len();
        // к осаждённым — приказ 0x34: пришедшая армия прорывает осаду (Q36)
        let relief = b.kind == BattleKind::Siege && side == Side::Defender;
        let name = if relief {
            "Снять осаду"
        } else {
            "Подкрепления"
        };
        p.button(
            &format!("{name} ({n})"),
            10,
            by,
            170,
            n > 0,
            Act::Reinforce,
        );
        p.button("Отступить", 190, by, 120, true, Act::Retreat);
        if b.kind == BattleKind::Siege && side == Side::Attacker {
            p.button("Штурм", 320, by, 100, true, Act::Assault);
        }
        if b.kind == BattleKind::Siege && side == Side::Defender {
            p.button("Вылазка", 320, by, 100, true, Act::Sally);
        }
    }
    if !view.msg.is_empty() {
        p.text(
            view.msg.clone(),
            "arial_10",
            GOLD,
            430,
            by + 7,
            (BATTLE.w - 440) as f32,
            Align::Left,
        );
    }
    hits.panel = p.hits;
}

/// Строка отряда: имя, люди, полоска морали, состояние.
fn row(
    p: &mut Paint,
    t: &crate::sim::SimTables,
    levels: &MoraleLevels,
    x: &Fighter,
    x0: i32,
    y: i32,
) {
    let active = x.state == FState::Fighting && !x.routed();
    p.text(
        fighter_label(t, x),
        "arial_10",
        if active { LIGHT } else { GREY },
        x0 + 8,
        y + 2,
        128.0,
        Align::Left,
    );
    p.text(
        format!("{}/{}", x.men, x.men0),
        "arial_10",
        if active { LIGHT } else { GREY },
        x0 + 136,
        y + 2,
        44.0,
        Align::Right,
    );
    // мораль 0…10: 10 делений по 7 px
    let mx = x0 + 186;
    p.fill(Color::srgba(0.0, 0.0, 0.0, 0.8), mx - 1, y + 3, 72, 10);
    let m = x.morale.clamp(levels.min, levels.max);
    let c = morale_color(m, levels);
    for i in 0..levels.max.max(1) {
        if i < m {
            p.fill(
                if active { c } else { GREY },
                mx + i as i32 * 7,
                y + 4,
                6,
                8,
            );
        }
    }
    let st = state_ru(x);
    if !st.is_empty() {
        p.text(st, "arial_10", RED, x0 + 186, y + 2, 72.0, Align::Center);
    }
}

// ---------------------------------------------------------------------------------------------
// табличка исхода
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn rebuild_result(
    mut commands: Commands,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    news: Res<BattleNews>,
    open: Res<OpenWindows>,
    result: Res<ResultView>,
    content: Option<Single<Entity, With<ResultContent>>>,
    mut hits: ResMut<BattleHits>,
) {
    let (Some(world), Some(data), Some(session), Some(content)) = (world, data, session, content)
    else {
        return;
    };
    if !open.is_changed() && !result.is_changed() {
        return;
    }
    let root = *content;
    commands.entity(root).despawn_children();
    hits.result.clear();
    let (true, Some(r)) = (open.is_open(WinKind::BattleResult), result.report.as_ref()) else {
        return;
    };
    let kname = |k: Option<usize>, rebels: bool| kingdom_name(&data, &session, k, rebels);
    let mname = |k: usize, m: KnightId| {
        news.names
            .get(&(k, m))
            .cloned()
            .unwrap_or_else(|| "Маршал".into())
    };
    let (title, head, sides) = report_lines(r, world.player, &kname, &mname);
    let mut p = Paint {
        commands: &mut commands,
        parent: root,
        origin: (RESULT.x, RESULT.y),
        hits: Vec::new(),
        fills: 0,
    };
    let win = title.starts_with("Победа");
    p.text(
        title,
        "old_eng_18",
        if win { GOLD } else { RED },
        0,
        10,
        RESULT.w as f32,
        Align::Center,
    );
    p.text(
        province_name(&data, r.province),
        "mon_cor_14",
        LIGHT,
        0,
        36,
        RESULT.w as f32,
        Align::Center,
    );
    for (i, l) in head.iter().enumerate() {
        p.text(
            l.clone(),
            "arial_10",
            SOFT,
            16,
            60 + i as i32 * 14,
            (RESULT.w - 32) as f32,
            Align::Left,
        );
    }
    let y0 = 60 + head.len() as i32 * 14 + 12;
    for (i, lines) in sides.iter().enumerate() {
        let x0 = 16 + i as i32 * (RESULT.w / 2);
        p.fill(if i == 0 { ATT } else { DEF }, x0 - 6, y0, 3, 16);
        for (j, l) in lines.iter().enumerate() {
            p.text(
                l.clone(),
                if j == 0 { "mon_cor_14" } else { "arial_10" },
                if j == 0 { LIGHT } else { SOFT },
                x0,
                y0 + if j == 0 { 0 } else { 6 + j as i32 * 14 },
                (RESULT.w / 2 - 24) as f32,
                Align::Left,
            );
        }
    }
    p.button(
        "Хорошо",
        (RESULT.w - 120) / 2,
        RESULT.h - 36,
        120,
        true,
        Act::CloseResult,
    );
    hits.result = p.hits;
}

// ---------------------------------------------------------------------------------------------
// вести
// ---------------------------------------------------------------------------------------------

fn draw_news(
    mut commands: Commands,
    time: Res<Time>,
    news: Res<BattleNews>,
    root: Option<Single<Entity, With<NewsRoot>>>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut pointer: ResMut<UiPointer>,
    mut shown: Local<Vec<(String, u32)>>,
) {
    let Some(root) = root else { return };
    // вести под боевой сценой не рисуем (Q16): строки гаснут
    if scene.is_some_and(|s| s.battle.is_some()) {
        if !shown.is_empty() {
            shown.clear();
            commands.entity(*root).despawn_children();
        }
        return;
    }
    let now = time.elapsed_secs();
    // строки вестей — интерфейс: щелчок по ним не уходит карте и армиям
    let blocks: Vec<(Place, IRect)> = (0..news.items.len())
        .map(|i| {
            let r = IRect::new(NEWS_POS.0 - 4, NEWS_POS.1 + i as i32 * 18, NEWS_W, 17);
            (Place::TopLeft, r)
        })
        .collect();
    if pointer.blocks != blocks {
        pointer.blocks = blocks;
    }
    // прозрачность ступенями — перерисовка не каждый кадр
    let want: Vec<(String, u32)> = news
        .items
        .iter()
        .map(|n| {
            let left = NEWS_SECS - (now - n.born);
            (n.text.clone(), (left.clamp(0.0, 2.0) * 4.0) as u32)
        })
        .collect();
    if *shown == want {
        return;
    }
    *shown = want;
    commands.entity(*root).despawn_children();
    for (i, n) in news.items.iter().enumerate() {
        let left = NEWS_SECS - (now - n.born);
        let a = (left / 2.0).clamp(0.0, 1.0);
        let y = -(i as f32) * 18.0;
        commands.spawn((
            ChildOf(*root),
            Sprite::from_color(
                Color::srgba(0.05, 0.04, 0.03, 0.75 * a),
                Vec2::new(NEWS_W as f32, 17.0),
            ),
            Anchor::TOP_LEFT,
            Transform::from_xyz(-4.0, y + 1.0, 0.0),
        ));
        commands.spawn((
            ChildOf(*root),
            BitmapText::new(n.text.clone(), "mon_cor_14")
                .color(n.color.with_alpha(a))
                .shadow(Color::BLACK.with_alpha(a))
                .width(412.0),
            Transform::from_xyz(0.0, y, 0.1),
        ));
    }
}

// ---------------------------------------------------------------------------------------------
// бой на карте
// ---------------------------------------------------------------------------------------------

/// Над каждым идущим боем — скрещённые клинки и полоска перевеса.
#[allow(clippy::type_complexity)]
fn sync_marks(
    mut commands: Commands,
    time: Res<Time>,
    world: Option<Res<SimWorldRes>>,
    root: Option<Single<Entity, With<StratRoot>>>,
    marks: Query<(Entity, &BattleMark, &Children)>,
    mut bars: Query<(&MarkBar, &mut Sprite, &mut Transform), Without<MarkBlade>>,
    mut blades: Query<(&MarkBlade, &mut Transform), Without<MarkBar>>,
) {
    let (Some(world), Some(root)) = (world, root) else {
        return;
    };
    let w = &world.0;
    for (e, m, _) in &marks {
        if !w.armies.battles.contains_key(&m.0) {
            commands.entity(e).despawn();
        }
    }
    for (&bid, b) in &w.armies.battles {
        if marks.iter().any(|(_, m, _)| m.0 == bid) {
            continue;
        }
        let s = strat_of(b.pos);
        let mark = commands
            .spawn((
                ChildOf(*root),
                BattleMark(bid),
                Transform::from_translation(
                    (strat_local(s) + Vec2::new(0.0, 74.0))
                        .extend(Z_OBJECT + depth(s) * Z_DEPTH + 0.001),
                ),
                Visibility::Inherited,
            ))
            .id();
        for sign in [1.0f32, -1.0] {
            commands.spawn((
                ChildOf(mark),
                MarkBlade(sign),
                Sprite::from_color(Color::srgb(0.88, 0.88, 0.92), Vec2::new(4.0, 30.0)),
                Transform::from_rotation(Quat::from_rotation_z(sign * 0.7)),
            ));
        }
        commands.spawn((
            ChildOf(mark),
            Sprite::from_color(Color::BLACK, Vec2::new(54.0, 8.0)),
            Anchor::CENTER_LEFT,
            Transform::from_xyz(-27.0, -22.0, -0.0001),
        ));
        for side in [Side::Attacker, Side::Defender] {
            commands.spawn((
                ChildOf(mark),
                MarkBar(side),
                Sprite::from_color(
                    if side == Side::Attacker { ATT } else { DEF },
                    Vec2::new(25.0, 6.0),
                ),
                Anchor::CENTER_LEFT,
                Transform::from_xyz(-26.0, -22.0, 0.0),
            ));
        }
    }
    let t = time.elapsed_secs();
    for (_, m, children) in &marks {
        let f: Option<&Fight> = w.combat.fights.get(&m.0);
        let (a, d) = f.map_or((1, 1), |f| {
            (f.side_men(Side::Attacker), f.side_men(Side::Defender))
        });
        let aw = if a + d > 0 {
            52.0 * a as f32 / (a + d) as f32
        } else {
            26.0
        };
        for c in children.iter() {
            if let Ok((bar, mut sprite, mut tf)) = bars.get_mut(c) {
                match bar.0 {
                    Side::Attacker => {
                        sprite.custom_size = Some(Vec2::new(aw.max(0.5), 6.0));
                        tf.translation.x = -26.0;
                    }
                    Side::Defender => {
                        sprite.custom_size = Some(Vec2::new((52.0 - aw).max(0.5), 6.0));
                        tf.translation.x = -26.0 + aw;
                    }
                }
            }
            if let Ok((blade, mut tf)) = blades.get_mut(c) {
                // клинки сходятся и расходятся — звон схватки
                let swing = (t * 7.0 + m.0 as f32).sin() * 0.25;
                tf.rotation = Quat::from_rotation_z(blade.0 * (0.7 + swing));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::battle::SideReport;

    fn levels() -> MoraleLevels {
        MoraleLevels {
            min: 0,
            max: 10,
            base: 10,
            surrender: 0,
            retreat: 4,
            terrible: 2,
            low: 5,
            average: 8,
        }
    }

    #[test]
    fn morale_colors_follow_morale_in2() {
        let l = levels();
        assert_eq!(morale_color(2, &l), Color::srgb_u8(215, 50, 10));
        assert_eq!(morale_color(4, &l), Color::srgb_u8(240, 170, 15));
        assert_eq!(morale_color(8, &l), Color::srgb_u8(200, 210, 10));
        assert_eq!(morale_color(10, &l), Color::srgb_u8(10, 220, 30));
    }

    #[test]
    fn plaque_lines_for_player_side() {
        let side = |k: Option<usize>, start, end| SideReport {
            kingdom: k,
            men_start: start,
            men_end: end,
            ..Default::default()
        };
        let mut r = BattleReport {
            battle: 3,
            kind: BattleKind::TownAssault,
            province: 1,
            winner: Side::Attacker,
            ended_ms: 0,
            secs: 14,
            sides: [side(Some(0), 160, 120), side(Some(5), 100, 0)],
            happiness: -2,
            conquered: true,
            plundered: false,
            sally: false,
        };
        r.sides[0].xp = 3000;
        r.sides[0].promoted = 1;
        r.sides[1].marshals = vec![(5, 7, Fate::Captured, true)];
        r.sides[1].fled = 2;
        let kn = |k: Option<usize>, rebels: bool| {
            if rebels {
                "Мятежники".into()
            } else {
                format!("Держава {}", k.unwrap())
            }
        };
        let mn = |_: usize, m: KnightId| format!("Рыцарь {m}");
        let (title, head, sides) = report_lines(&r, Some(0), &kn, &mn);
        assert_eq!(title, "Победа!");
        assert!(head[0].contains("Штурм города") && head[0].contains("14 с"));
        assert!(head.contains(&"Город взят — взятие власти.".to_owned()));
        assert!(head.iter().any(|l| l.contains("-2")));
        assert_eq!(sides[0][1], "Воинов: 160 → 120");
        assert!(sides[0].iter().any(|l| l == "Опыт: +3000 (повышено: 1)"));
        assert!(sides[1].iter().any(|l| l == "Рыцарь 7 — король в плену"));
        assert!(sides[1].iter().any(|l| l.starts_with("Бежало: 2")));
        let (title, ..) = report_lines(&r, Some(5), &kn, &mn);
        assert_eq!(title, "Поражение");
        let (title, ..) = report_lines(&r, Some(9), &kn, &mn);
        assert_eq!(title, "Бой окончен");
    }

    #[test]
    fn every_battle_kind_has_a_name() {
        for k in [
            BattleKind::OpenField,
            BattleKind::Plunder,
            BattleKind::TownAssault,
            BattleKind::Siege,
            BattleKind::RiverCross,
            BattleKind::CampAssault,
            BattleKind::FortifiedCampAssault,
            BattleKind::Sea,
        ] {
            assert!(!kind_ru(k).is_empty());
        }
    }
}
