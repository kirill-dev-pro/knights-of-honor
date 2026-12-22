//! Королевская семья (Q10) в Bevy: окно «Правящая династия» (F5, `royal_family.in2`) и свитки семьи.
//!
//! Окно: король и королева в рамках `royalfamily/kingframe` (большие портреты Q9), имя, титул по культуре
//! державы (`kingdoms_<эпоха>.ini`), «Королевство Англия», возраст (`kage.tsv`), пять талантов со звёздами
//! (`[king_skills]`); принцы и принцессы — портрет (младенец — `baby`), имя и возраст, звёзды пяти
//! талантов, супруг(а) с гербом, корона наследника (щелчок по короне или портрету — назначить / снять),
//! служба при дворе (значок профессии: назначить из резерва / отозвать), «Брак…» — диалог кандидатов.
//! Плашка «Заявить о своих правах» — заявка на корону империи (Q19, `SimWorld::claim_title`).
//!
//! Свитки поверх всего (`Messages/msg_back`): претензия родственного дома (`claim*.ini`, ответ «да» / «нет»,
//! последствия — в подсказке) и вести семьи (рождения, совершеннолетие, свадьбы, бездетность, смерть
//! короля и наследование, мятеж братьев, смута, итог претензий).
//!
//! Сим — `crate::sim::family*` на [`SimWorldRes`]; таблицы — [`FamilyTablesRes`] (`data/family.json`,
//! `web/prepare_family_assets.py`). Время семьи — `family_time` каждый кадр после тактов ядра.
//! Отладка (smoke Q10): Shift+N — рождение принца, Shift+O — дети входят в возраст, Shift+R — умирает
//! король родственного дома (претензия).

use std::collections::HashMap;

use bevy::asset::LoadState;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use serde_json::Value;

use super::assets::RawBytes;
use super::court::KnightTablesRes;
use super::load::GameData;
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, BitmapText, Fonts, layout_bitmap_text};
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind, Z_TOOLTIP, Z_WINDOW, refresh_windows};
use crate::data::politmap::ProvinceId;
use crate::data::screens::IRect;
use crate::sim::court::{Portrait, Task};
use crate::sim::family::{
    Accession, ClaimOutcome, ESPIONAGE_PCT_PER_STAR, Family, FamilyEvent, FamilyTables,
    KingdomTitles, Member, MemberId, PendingClaim, Sex, Talent, WARFARE_MORALE_PER_STAR,
    religion_bonus, service_stars, spinoff_text_key,
};
use crate::sim::family_world::Post;
use crate::sim::knights::{KnightTables, fill_tags, profession_key};
use crate::sim::knights_world::DeathCause;
use crate::sim::tables::{Profession, SimTables};
use crate::sim::{ActionError, SimWorld};
use crate::view::{Place, virtual_to_world};

// ---------------------------------------------------------------------------------------------
// геометрия `royal_family.in2` (от левого верхнего угла окна) и свитка
// ---------------------------------------------------------------------------------------------

const KING: IRect = IRect::new(110, 76, 123, 147);
const QUEEN: IRect = IRect::new(457, 75, 123, 147);
/// Окно портрета в рамке `kingframe`: рамка 6 px с тенью.
const HOLE: IRect = IRect::new(8, 7, 105, 130);
const KING_NAME: IRect = IRect::new(240, 71, 200, 25);
const KING_TITLE: IRect = IRect::new(240, 90, 200, 25);
const KINGDOM_NAME: IRect = IRect::new(240, 106, 200, 25);
const KING_AGE: IRect = IRect::new(240, 122, 200, 25);
const KING_JOB: IRect = IRect::new(98, 62, 33, 33);
/// `[king_skills]` 240,148: строки через 15 px, звёзды с x 70 / 83 / 96.
const SKILLS: (i32, i32) = (240, 148);
const QUEEN_NAME: IRect = IRect::new(587, 66, 200, 30);
const QUEEN_TITLE: IRect = IRect::new(587, 85, 200, 30);
const QUEEN_SHIELD: IRect = IRect::new(559, 145, 74, 83);
const CLAIM: IRect = IRect::new(281, 248, 283, 53);
const SONS: [(i32, i32); 3] = [(99, 349), (99, 437), (99, 522)];
const GIRLS: [(i32, i32); 3] = [(472, 353), (472, 437), (472, 521)];
/// `heir_crown_dx` / `heir_crown_dy` окна: корона слева от места сына.
const HEIR_DX: i32 = -40;
const HEIR_DY: i32 = 28;
/// Свиток 514×432 (как у свитков событий Q20).
const SCROLL: IRect = IRect::new(255, 150, 514, 432);
/// Колонка текста свитка справа от иллюстрации 212×299.
const COL_X: i32 = 248;
const COL_W: i32 = 232;
const ILL: (i32, i32) = (24, 66);
const BTN_Y: i32 = 352;
/// Кандидатов брака на странице — не больше; сколько влезет над вестью и кнопками свитка.
const MARRY_PAGE: usize = 7;
/// Строка кандидата брака.
const MARRY_ROW: i32 = 32;
const FLASH_SECS: f64 = 5.0;
const TIP_W: f32 = 340.0;

const LIGHT: Color = Color::srgb(230.0 / 255.0, 220.0 / 255.0, 190.0 / 255.0);
const GREY: Color = Color::srgb(180.0 / 255.0, 180.0 / 255.0, 180.0 / 255.0);
/// `textdisabled = 230,230,200` строк талантов.
const SKILL: Color = Color::srgb(230.0 / 255.0, 230.0 / 255.0, 200.0 / 255.0);
/// `textcolor = 173,173,173` строк супруга.
const SPOUSE: Color = Color::srgb(173.0 / 255.0, 173.0 / 255.0, 173.0 / 255.0);
const INK: Color = Color::srgb(59.0 / 255.0, 54.0 / 255.0, 24.0 / 255.0);
const INK_RED: Color = Color::srgb(0.55, 0.10, 0.06);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
const SHADOW: Color = Color::srgba(0.0, 0.0, 0.0, 0.85);

fn win_z() -> f32 {
    let i = WinKind::ALL
        .iter()
        .position(|k| *k == WinKind::Dynasty)
        .unwrap_or(3);
    // над фоном и подписями окна (`Z_WINDOW + 2·i`, +0.3, +0.5), под следующим окном
    Z_WINDOW + 2.0 * i as f32 + 0.6
}

// ---------------------------------------------------------------------------------------------
// ресурсы и компоненты
// ---------------------------------------------------------------------------------------------

/// Таблицы семьи (только чтение): строки, возрасты, таланты, титулы, таблица претензий.
#[derive(Resource, Deref)]
pub struct FamilyTablesRes(pub FamilyTables);

#[derive(Resource)]
struct FamilyPending {
    family: Handle<RawBytes>,
    court: Handle<RawBytes>,
}

/// Картинки окна и свитков; атласы двора Q9 (`ui/court/*`).
#[derive(Resource)]
struct FamilyArt {
    ui: HashMap<&'static str, Handle<Image>>,
    portraits: Handle<Image>,
    large: Handle<Image>,
    actions: Handle<Image>,
    star: Handle<Image>,
    shields_big: Handle<Image>,
    shields_small: Handle<Image>,
    /// Строки атласа `actions` (`court.json`).
    action_names: Vec<String>,
}

const UI_ART: &[&str] = &[
    "kingframe",
    "king_crown",
    "prince_crown",
    "baby",
    "button",
    "claim_but",
    "ico_nojob",
    "ico_prisoner",
    "msg_back",
    "seal",
    "ill_born_child",
    "ill_grown_prince",
    "ill_grown_princess",
    "ill_king_killed_in_battle",
    "ill_king_marries",
    "ill_declare_war",
    "ill_rebel_appear",
    "ill_lost_castle",
];

impl FamilyArt {
    fn ui(&self, key: &str) -> Handle<Image> {
        self.ui.get(key).cloned().unwrap_or_default()
    }

    fn action_row(&self, name: &str) -> Option<i32> {
        self.action_names
            .iter()
            .position(|n| n == name)
            .map(|i| i as i32)
    }
}

/// Состояние окна.
#[derive(Resource, Default)]
struct FamilyUi {
    /// Меню профессий у члена семьи в резерве.
    assign: Option<MemberId>,
    /// Диалог брака: член семьи и страница кандидатов.
    marry: Option<(MemberId, usize)>,
    /// Итог последнего действия и до какого времени (с) его показывать.
    msg: Option<(String, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Heir(MemberId),
    Job(MemberId),
    Assign(MemberId, Profession),
    Marry(MemberId),
    Propose(MemberId, usize, MemberId),
    Page(usize),
    Close,
    Claim(bool),
    ClaimTitle,
    NoticeOk,
}

#[derive(Clone, Debug, Default)]
struct Tip {
    title: String,
    body: String,
}

impl Tip {
    fn new(title: impl Into<String>, body: impl Into<String>) -> Option<Tip> {
        Some(Tip {
            title: title.into(),
            body: body.into(),
        })
    }
}

/// Активная область (экран): щелчок и/или подсказка. `layer`: 0 — окно, 1 — меню профессий, 2 — свиток
/// (модальный: пока он есть, нижние слои щелчков и подсказок не получают).
#[derive(Component)]
struct Hot {
    rect: IRect,
    layer: u8,
    /// Порядок рисования: из областей одного слоя под курсором берётся нарисованная позже.
    order: u32,
    act: Option<Act>,
    tip: Option<Tip>,
}

/// Подсветка при наведении: смена кадра (`frames`) или показ скрытого спрайта.
#[derive(Component)]
struct HoverLook {
    rect: IRect,
    layer: u8,
    frames: Option<(Option<Rect>, Rect)>,
}

#[derive(Component)]
struct WinRoot;

#[derive(Component)]
struct DialogRoot;

#[derive(Component)]
struct ClaimHover;

#[derive(Component)]
struct TipRoot;

#[derive(Component)]
struct TipBack;

#[derive(Component)]
struct TipTitle;

#[derive(Component)]
struct TipBody;

pub struct FamilyPlugin;

impl Plugin for FamilyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FamilyUi>()
            .add_systems(Startup, start_family_loading)
            .add_systems(
                Update,
                (
                    (finish_family_loading, init_world_families, family_time).chain(),
                    family_keys.before(super::ui::hotkeys),
                    family_pointer
                        .after(super::ui::update_pointer)
                        .before(super::ui::ui_clicks),
                    family_clicks
                        .after(family_pointer)
                        .before(super::ui::ui_clicks),
                    (family_flash, family_rebuild, family_hover, family_tooltip)
                        .chain()
                        .after(refresh_windows)
                        .before(layout_bitmap_text),
                ),
            );
    }
}

// ---------------------------------------------------------------------------------------------
// загрузка, старт семей, время
// ---------------------------------------------------------------------------------------------

fn nearest(assets: &AssetServer, path: String) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
        .load(path)
}

fn start_family_loading(mut commands: Commands, assets: Res<AssetServer>) {
    let ui = UI_ART
        .iter()
        .map(|&k| (k, nearest(&assets, format!("ui/family/{k}.png"))))
        .collect();
    commands.insert_resource(FamilyArt {
        ui,
        portraits: nearest(&assets, "ui/court/portraits_normal.png".into()),
        large: nearest(&assets, "ui/court/portraits_large.png".into()),
        actions: nearest(&assets, "ui/court/actions.png".into()),
        star: nearest(&assets, "ui/star.png".into()),
        shields_big: nearest(&assets, "ui/shields_big.png".into()),
        shields_small: nearest(&assets, "ui/shields_small.png".into()),
        action_names: Vec::new(),
    });
    commands.insert_resource(FamilyPending {
        family: assets.load("data/family.json"),
        court: assets.load("data/court.json"),
    });
    let at = |z: f32| Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(z));
    commands.spawn((WinRoot, at(win_z()), Visibility::Inherited));
    commands.spawn((DialogRoot, at(Z_TOOLTIP - 4.0), Visibility::Inherited));
    let tip = commands
        .spawn((
            TipRoot,
            Transform::from_xyz(0.0, 0.0, Z_TOOLTIP + 2.0),
            Visibility::Hidden,
        ))
        .id();
    commands.spawn((
        ChildOf(tip),
        TipBack,
        Sprite::from_color(Color::srgba(0.08, 0.07, 0.05, 0.93), Vec2::ONE),
        Anchor::TOP_LEFT,
        Transform::from_xyz(-5.0, 4.0, 0.0),
    ));
    commands.spawn((
        ChildOf(tip),
        TipTitle,
        BitmapText::new("", "mon_cor_14")
            .color(GOLD)
            .shadow(Color::BLACK)
            .width(TIP_W),
        Transform::from_xyz(0.0, 0.0, 0.1),
    ));
    commands.spawn((
        ChildOf(tip),
        TipBody,
        BitmapText::new("", "tooltips")
            .color(LIGHT)
            .shadow(Color::BLACK)
            .width(TIP_W),
        Transform::from_xyz(0.0, -18.0, 0.1),
    ));
}

fn finish_family_loading(
    mut commands: Commands,
    pending: Option<Res<FamilyPending>>,
    data: Option<Res<GameData>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
    mut art: ResMut<FamilyArt>,
) {
    let (Some(p), Some(data)) = (pending, data) else {
        return;
    };
    for h in [&p.family, &p.court] {
        if let Some(LoadState::Failed(e)) = assets.get_load_state(h) {
            error!("семья: таблицы не загрузились: {e}");
            commands.remove_resource::<FamilyPending>();
            return;
        }
    }
    let (Some(fam), Some(court)) = (raw.get(&p.family), raw.get(&p.court)) else {
        return;
    };
    commands.remove_resource::<FamilyPending>();
    let court: Value = serde_json::from_slice(&court.0).unwrap_or(Value::Null);
    art.action_names = court["atlas"]["actions"]["names"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    match FamilyTables::from_json(&fam.0, Some(&data.world)) {
        Ok(ft) => {
            info!(
                "семья: {} строк, {} талантов, титулы {} эпох",
                ft.texts.len(),
                ft.talents.len(),
                ft.titles.len()
            );
            commands.insert_resource(FamilyTablesRes(ft));
        }
        Err(e) => error!("семья: {e}"),
    }
}

/// Семьи держав — когда есть мир, таблицы ядра, двора и семьи. Проверка каждый кадр: старт кампании
/// (Q4) подменяет мир новым.
fn init_world_families(
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    ft: Option<Res<FamilyTablesRes>>,
    data: Option<Res<GameData>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let (Some(tables), Some(kt), Some(_), Some(data), Some(mut world)) =
        (tables, kt, ft, data, world)
    else {
        return;
    };
    if world.families_ready() {
        return;
    }
    world.init_families(&tables, &kt, &data.world);
    let p = world.player;
    info!(
        "семья: семьи заведены; у игрока {}",
        p.map_or_else(
            || "нет державы".into(),
            |p| {
                let f = &world.kingdoms[p].court.family;
                format!(
                    "король {}, детей {}",
                    f.king.as_ref().map_or("—", |k| k.name.as_str()),
                    f.children.len()
                )
            }
        )
    );
}

/// Время семьи (после тактов ядра): разбор погибших, раз в игровую минуту — такт семьи.
fn family_time(
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    ft: Option<Res<FamilyTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let (Some(tables), Some(kt), Some(ft), Some(mut world)) = (tables, kt, ft, world) else {
        return;
    };
    if !world.families_ready() {
        return;
    }
    let w = world.bypass_change_detection();
    let sig = |w: &SimWorld| {
        (
            w.events.len(),
            w.player.map(|p| {
                let f = &w.kingdoms[p].court.family;
                (f.claims.len(), f.notices.len(), f.children.len())
            }),
        )
    };
    let before = sig(w);
    w.family_update(&tables, &ft, &kt);
    if sig(w) != before {
        world.set_changed();
    }
}

// ---------------------------------------------------------------------------------------------
// ввод
// ---------------------------------------------------------------------------------------------

/// Модальный свиток (претензия, весть, брак) на экране.
fn modal(hots: &Query<&Hot>) -> bool {
    hots.iter().any(|h| h.layer >= 2)
}

fn shift(keys: &ButtonInput<KeyCode>) -> bool {
    keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
}

/// Esc закрывает меню профессий и диалог брака, Esc / Enter — весть; под претензией Esc не закрывает окна.
/// Отладка: Shift+N / Shift+O / Shift+R.
#[allow(clippy::too_many_arguments)]
fn family_keys(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut ui: ResMut<FamilyUi>,
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    ft: Option<Res<FamilyTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let (Some(t), Some(kt), Some(ft), Some(mut world)) = (tables, kt, ft, world) else {
        return;
    };
    let Some(p) = world.player else { return };
    let esc = keys.just_pressed(KeyCode::Escape);
    let enter = keys.just_pressed(KeyCode::Enter);
    let f = &world.kingdoms[p].court.family;
    let (claims, notices) = (!f.claims.is_empty(), !f.notices.is_empty());
    if esc && claims {
        keys.clear_just_pressed(KeyCode::Escape);
    } else if (esc || enter) && notices {
        drop_notice(&mut world.kingdoms[p].court.family);
        keys.clear_just_pressed(KeyCode::Escape);
    } else if esc && (ui.marry.is_some() || ui.assign.is_some()) {
        ui.marry = None;
        ui.assign = None;
        keys.clear_just_pressed(KeyCode::Escape);
    }
    if !shift(&keys) {
        return;
    }
    if keys.just_pressed(KeyCode::KeyN) {
        let born = world
            .royal_birth(&t, &kt, p, Some(Sex::Male))
            .or_else(|| world.royal_birth(&t, &kt, p, Some(Sex::Female)));
        info!("семья (отладка): рождение → {born:?}");
    }
    if keys.just_pressed(KeyCode::KeyO) {
        let now = world.clock.game_ms as i64;
        let f = &mut world.kingdoms[p].court.family;
        for c in f.children.iter_mut().filter(|c| !c.grown) {
            let life = c.die_ms - c.born_ms;
            c.born_ms = now - life / 8 - 1;
            c.die_ms = c.born_ms + life;
        }
        f.next_tick_ms = now as u64;
        info!("семья (отладка): дети входят в возраст");
    }
    if keys.just_pressed(KeyCode::KeyR) {
        // родня игрока; лучше та, у которой другой родни нет — тогда претендент точно игрок
        let kin = world.kin_of(p);
        let pick = kin
            .iter()
            .copied()
            .find(|&b| world.kin_of(b) == vec![p])
            .or_else(|| kin.first().copied());
        match pick {
            Some(b) => {
                let ok = world.king_dies(&t, &ft, &kt, b, DeathCause::Age);
                info!(
                    "семья (отладка): умер король {} ({ok}); претензий у игрока {}",
                    world.kingdoms[b].key,
                    world.kingdoms[p].court.family.claims.len()
                );
            }
            None => info!("семья (отладка): у игрока нет родни"),
        }
    }
}

/// Убрать первую весть (и все с тем же временем — они показаны одним свитком).
fn drop_notice(f: &mut Family) {
    let Some(&(ms, _)) = f.notices.first() else {
        return;
    };
    let n = f.notices.iter().take_while(|(t, _)| *t == ms).count();
    f.notices.drain(..n);
}

/// Свиток — интерфейс на весь экран (карта под ним щелчков и наведения не получает).
fn family_pointer(hots: Query<&Hot>, mut pointer: ResMut<UiPointer>) {
    if pointer.screen.is_some() && modal(&hots) {
        pointer.claim(Place::Center);
    }
}

fn hovered<'a>(hots: &'a Query<&Hot>, v: Vec2) -> Option<&'a Hot> {
    let min = if modal(hots) { 2 } else { 0 };
    hots.iter()
        .filter(|h| h.layer >= min && h.rect.contains(v.x, v.y))
        .max_by_key(|h| (h.layer, h.order))
}

fn action_error(e: &ActionError) -> String {
    match e {
        ActionError::CourtFull => "Все места при дворе заняты.".into(),
        ActionError::NoKnight => "Он ещё не рыцарь: принц должен войти в возраст.".into(),
        ActionError::Busy => "Уже служит при дворе.".into(),
        ActionError::AtWar => "С этой державой идёт война.".into(),
        ActionError::NothingToDo => "Сейчас это невозможно.".into(),
        other => format!("Нельзя: {other:?}"),
    }
}

#[allow(clippy::too_many_arguments)]
fn family_clicks(
    pointer: Res<UiPointer>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    hots: Query<&Hot>,
    time: Res<Time>,
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    ft: Option<Res<FamilyTablesRes>>,
    data: Option<Res<GameData>>,
    world: Option<ResMut<SimWorldRes>>,
    mut ui: ResMut<FamilyUi>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(v) = pointer.at(Place::Center) else { return };
    let is_modal = modal(&hots);
    let hit = hovered(&hots, v);
    if is_modal || hit.is_some() {
        // щелчок принадлежит окну семьи: ни закрытию окон, ни карте, ни двору
        buttons.clear_just_pressed(MouseButton::Left);
    }
    if ui.assign.is_some() && !hit.is_some_and(|h| h.layer == 1) {
        ui.assign = None;
    }
    let Some(act) = hit.and_then(|h| h.act.clone()) else {
        return;
    };
    let (Some(t), Some(kt), Some(ft), Some(mut world)) = (tables, kt, ft, world) else {
        return;
    };
    let Some(p) = world.player else { return };
    let now = time.elapsed_secs_f64();
    let name_of = |w: &SimWorld, k: usize, m: MemberId| {
        w.kingdoms[k]
            .court
            .family
            .member(m)
            .map_or_else(String::new, |m| kt.name(&m.name, "base"))
    };
    let msg = match act {
        Act::Heir(m) => match world.set_heir(p, m) {
            Ok(()) if world.kingdoms[p].court.family.heir == Some(m) => Some(format!(
                "Принц {} — наследник престола.",
                name_of(&world, p, m)
            )),
            Ok(()) => Some("Наследник не назначен: трон перейдёт старшему из сыновей.".into()),
            Err(e) => Some(action_error(&e)),
        },
        Act::Job(m) => match world.member_post(p, m) {
            Some(Post::Court(_)) => Some(match world.recall_family(&t, p, m) {
                Ok(()) => format!(
                    "{} оставил службу: место при дворе свободно.",
                    name_of(&world, p, m)
                ),
                Err(e) => action_error(&e),
            }),
            Some(Post::Reserve(_)) => {
                ui.assign = Some(m);
                None
            }
            None => Some(action_error(&ActionError::NoKnight)),
        },
        Act::Assign(m, prof) => {
            ui.assign = None;
            Some(match world.assign_family(&t, &kt, p, m, prof) {
                Ok(id) => {
                    let work = world.kingdoms[p]
                        .court
                        .get(id)
                        .map_or_else(String::new, |k| kt.work_title(k, "base"));
                    format!(
                        "{} служит при дворе: {work}, без жалованья.",
                        name_of(&world, p, m)
                    )
                }
                Err(e) => action_error(&e),
            })
        }
        Act::Marry(m) => {
            // весть прошлого действия к свитку брака не относится
            ui.msg = None;
            ui.marry = Some((m, 0));
            None
        }
        Act::Page(n) => {
            if let Some((m, _)) = ui.marry {
                ui.marry = Some((m, n));
            }
            None
        }
        Act::Close => {
            ui.marry = None;
            ui.assign = None;
            None
        }
        Act::Propose(m, b, mb) => {
            let other = name_of(&world, b, mb);
            match world.propose_marriage(&t, p, m, b, mb) {
                Ok(true) => {
                    ui.marry = None;
                    Some(format!("Свадьба: {} и {other}.", name_of(&world, p, m)))
                }
                Ok(false) => {
                    let key = &world.kingdoms[b].key;
                    let who = data
                        .as_ref()
                        .and_then(|d| d.declension.form(key, "base").map(str::to_owned))
                        .unwrap_or_else(|| key.clone());
                    Some(format!("{who} отвергает предложение: свадьбы не будет."))
                }
                Err(e) => Some(action_error(&e)),
            }
        }
        Act::Claim(yes) => match world.answer_claim(&t, &ft, 0, yes) {
            Ok(_) => None,
            Err(e) => Some(action_error(&e)),
        },
        // Q19: заявка на титул — семь сильнейших держав голосуют, нужно единогласие; итог — окно выборов
        Act::ClaimTitle => match world.claim_title(&t, p) {
            Ok(true) => Some("Выборщики единодушны: корона империи — наша!".into()),
            Ok(false) => Some("Заявка отвергнута — итог в окне выборов (Y).".into()),
            Err(e) => Some(e.text_ru()),
        },
        Act::NoticeOk => {
            drop_notice(&mut world.kingdoms[p].court.family);
            None
        }
    };
    if let Some(s) = msg {
        ui.msg = Some((s, now + FLASH_SECS));
    }
}

fn family_flash(time: Res<Time>, mut ui: ResMut<FamilyUi>) {
    if ui
        .msg
        .as_ref()
        .is_some_and(|(_, until)| time.elapsed_secs_f64() > *until)
    {
        ui.msg = None;
    }
}

// ---------------------------------------------------------------------------------------------
// имена и теги строк
// ---------------------------------------------------------------------------------------------

fn cap_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

fn rect_of([x, y, w, h]: [i32; 4]) -> Rect {
    Rect::new(x as f32, y as f32, (x + w) as f32, (y + h) as f32)
}

fn portrait_src(i: Portrait, large: bool) -> [i32; 4] {
    let (w, h) = if large { (86, 106) } else { (50, 63) };
    let i = i as i32;
    [(i % 32) * w, (i / 32) * h, w, h]
}

/// Значения тегов строк семьи (`<KINGDOM:gen>`, `<NAME>`, `<REALM1:acc>`…). Имена — ключи `court.json`.
#[derive(Default, Clone)]
struct Tags {
    kingdom: Option<usize>,
    king_name: Option<String>,
    name: Option<String>,
    title: Option<String>,
    spouse_name: Option<String>,
    spouse_title: Option<String>,
    spouse_kingdom: Option<usize>,
    heir_name: Option<String>,
    heir_title: Option<String>,
    brothers: Vec<String>,
    realms: Vec<ProvinceId>,
    claim: Option<usize>,
    split: Option<usize>,
    spinoff: Option<String>,
}

/// Всё, что нужно рисованию.
struct Cx<'a> {
    data: &'a GameData,
    w: &'a SimWorld,
    t: &'a SimTables,
    ft: &'a FamilyTables,
    kt: &'a KnightTables,
    art: &'a FamilyArt,
    fonts: &'a Fonts,
    p: usize,
}

impl Cx<'_> {
    fn fam(&self) -> &Family {
        &self.w.kingdoms[self.p].court.family
    }

    fn fam_of(&self, k: usize) -> &Family {
        &self.w.kingdoms[k].court.family
    }

    fn kingdom(&self, k: usize, case: &str) -> String {
        let key = &self.w.kingdoms[k].key;
        self.data
            .declension
            .form(key, case)
            .map(str::to_owned)
            .or_else(|| {
                self.data
                    .world
                    .period(self.w.period)
                    .kingdoms
                    .get(k)
                    .map(|x| x.name.ru.clone())
            })
            .unwrap_or_else(|| key.clone())
    }

    fn realm(&self, id: ProvinceId, case: &str) -> String {
        let p = self.data.world.province(id);
        p.and_then(|p| self.data.declension.form(&p.key, case).map(str::to_owned))
            .or_else(|| p.map(|p| p.name.ru.clone()))
            .unwrap_or_else(|| "?".into())
    }

    fn titles(&self, k: usize) -> KingdomTitles {
        self.ft.kingdom_titles(self.w.period, &self.w.kingdoms[k].key)
    }

    fn king_title(&self, k: usize, case: &str) -> String {
        self.ft.title(&self.titles(k).king, case)
    }

    /// Титул члена семьи державы `k`: король, королева, принц, принцесса.
    fn member_title_key(&self, k: usize, m: &Member) -> String {
        let f = self.fam_of(k);
        if f.is_king(m.id) {
            self.titles(k).king
        } else if f.queen.as_ref().is_some_and(|q| q.id == m.id) {
            self.titles(k).queen
        } else if m.sex == Sex::Male {
            "prince".into()
        } else {
            "princess".into()
        }
    }

    fn name(&self, key: &str, case: &str) -> String {
        self.kt.name(key, case)
    }

    fn tag(&self, tg: &Tags, name: &str, case: &str) -> Option<String> {
        let king_of = |k: usize| self.fam_of(k).king.as_ref().map(|m| m.name.clone());
        Some(match name {
            "KINGDOM" => self.kingdom(tg.kingdom?, case),
            "KINGTITLE" => self.king_title(tg.kingdom?, case),
            "KINGHOOD" => self.ft.kinghood(&self.titles(tg.kingdom?).title, case),
            "KINGNAME" => self.name(&tg.king_name.clone().or_else(|| king_of(tg.kingdom?))?, case),
            "NAME" => self.name(tg.name.as_ref()?, case),
            "TITLE" => self.ft.title(tg.title.as_ref()?, case),
            "SPOUSENAME" => self.name(tg.spouse_name.as_ref()?, case),
            "SPOUSETITLE" => self.ft.title(tg.spouse_title.as_ref()?, case),
            "SPOUSEKINGDOM" => self.kingdom(tg.spouse_kingdom?, case),
            "HEIRNAME" => self.name(tg.heir_name.as_ref()?, case),
            "HEIRTITLE" => self.ft.title(tg.heir_title.as_ref()?, case),
            "BROTHER1NAME" => self.name(tg.brothers.first()?, case),
            "BROTHER2NAME" => self.name(tg.brothers.get(1)?, case),
            "REALM1" => self.realm(*tg.realms.first()?, case),
            "REALM2" => self.realm(*tg.realms.get(1)?, case),
            "REALM3" => self.realm(*tg.realms.get(2)?, case),
            "CLAIMKINGTITLE" => self.king_title(tg.claim?, case),
            "CLAIMKINGDOM" => self.kingdom(tg.claim?, case),
            "SPLITTEDKINGDOM" => self.kingdom(tg.split?, case),
            "SPLITTEDKINGTITLE" => self.king_title(tg.split?, case),
            "SPLITTEDKINGNAME" => self.name(&king_of(tg.split?)?, case),
            "SPINOFF" => tg.spinoff.clone()?,
            _ => return None,
        })
    }

    /// Строка `таблица;ключ` семьи с тегами (первая буква — заглавная).
    fn fill(&self, key: &str, tg: &Tags) -> String {
        self.fill_text(self.ft.text(key).unwrap_or(key), tg)
    }

    fn fill_text(&self, text: &str, tg: &Tags) -> String {
        cap_first(&fill_tags(text, |n, c| self.tag(tg, n, c)))
    }

    fn talent_name(&self, i: usize) -> String {
        self.ft
            .talents
            .get(i)
            .map_or_else(|| format!("Талант {}", i + 1), |t| t.name.clone())
    }

    /// Звёзды талантов строкой: «Экономика 2, Политика 1…».
    fn talents_line(&self, m: &Member) -> String {
        Talent::ALL
            .iter()
            .map(|t| format!("{} {}", self.talent_name(t.index()), m.talent(*t)))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn talent_effect(&self, talent: Talent, s: u8) -> String {
        let n = s as i64;
        match talent {
            Talent::Economy => format!(
                "Сейчас: +{} золота с каждого города, ввоз дешевле на {} %.",
                self.t.king_economy.town_gold(s),
                self.t.king_economy.import_discount(s)
            ),
            Talent::Diplomacy => format!(
                "Сейчас: +{} к согласию держав на брак (отношения — Q11).",
                15 * n
            ),
            Talent::Warfare => format!(
                "Сейчас: боевой дух армий +{} (Q15).",
                WARFARE_MORALE_PER_STAR * n
            ),
            Talent::Espionage => format!(
                "Сейчас: успех шпионов +{} % (Q13).",
                ESPIONAGE_PCT_PER_STAR * n
            ),
            Talent::Religion => format!(
                "Сейчас: обращение провинций {:+} % (Q12).",
                religion_bonus(self.t, s).conversion_pct
            ),
        }
    }

    fn age(&self, m: &Member, case: &str) -> String {
        self.ft.age(m.stage(self.w.clock.game_ms), case).to_owned()
    }
}

// ---------------------------------------------------------------------------------------------
// рисование
// ---------------------------------------------------------------------------------------------

/// Перо: сущности — дети корня в координатах экрана от начала `o`.
struct Pen<'a, 'w, 's> {
    c: &'a mut Commands<'w, 's>,
    root: Entity,
    fonts: &'a Fonts,
    o: (i32, i32),
    layer: u8,
    seq: u32,
}

#[allow(clippy::too_many_arguments)]
impl Pen<'_, '_, '_> {
    fn tf(&self, x: i32, y: i32, dz: f32) -> Transform {
        Transform::from_xyz((self.o.0 + x) as f32, -((self.o.1 + y) as f32), dz)
    }

    fn image(
        &mut self,
        img: Handle<Image>,
        src: Option<[i32; 4]>,
        x: i32,
        y: i32,
        size: Option<Vec2>,
        dz: f32,
    ) -> Entity {
        let tf = self.tf(x, y, dz);
        self.c
            .spawn((
                ChildOf(self.root),
                Sprite {
                    image: img,
                    rect: src.map(rect_of),
                    custom_size: size,
                    ..default()
                },
                Anchor::TOP_LEFT,
                tf,
            ))
            .id()
    }

    fn fill(&mut self, color: Color, x: i32, y: i32, w: i32, h: i32, dz: f32) -> Entity {
        let tf = self.tf(x, y, dz);
        self.c
            .spawn((
                ChildOf(self.root),
                Sprite::from_color(color, Vec2::new(w.max(0) as f32, h.max(0) as f32)),
                Anchor::TOP_LEFT,
                tf,
            ))
            .id()
    }

    fn outline(&mut self, color: Color, x: i32, y: i32, w: i32, h: i32, dz: f32) {
        self.fill(color, x - 1, y - 1, w + 2, 1, dz);
        self.fill(color, x - 1, y + h, w + 2, 1, dz);
        self.fill(color, x - 1, y, 1, h, dz);
        self.fill(color, x + w, y, 1, h, dz);
    }

    fn lines(&self, s: &str, font: &str, w: f32) -> i32 {
        self.fonts
            .get(font)
            .map_or(1, |f| f.font.wrap(s, w).len().max(1)) as i32
    }

    /// Текст в бокс шириной `w`; возвращает y под последней строкой.
    fn text(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        x: i32,
        y: i32,
        w: i32,
        align: Align,
        shadow: Option<Color>,
    ) -> i32 {
        let s = s.into();
        let n = self.lines(&s, font, w as f32);
        let h = self.fonts.height(font);
        let mut t = BitmapText::new(s, font)
            .color(color)
            .align(align)
            .width(w as f32);
        if let Some(sh) = shadow {
            t = t.shadow(sh);
        }
        let tf = self.tf(x, y, 0.2);
        self.c.spawn((ChildOf(self.root), t, tf));
        y + (n as f32 * h).ceil() as i32
    }

    /// Подпись в прямоугольнике контрола `.in2`: по вертикали — по центру, `textoffset = 0,-1`.
    fn label(&mut self, s: impl Into<String>, font: &str, color: Color, r: IRect, shadow: bool) {
        let h = self.fonts.height(font);
        let y = r.y + ((r.h as f32 - h) / 2.0).max(0.0).round() as i32 - 1;
        self.text(
            s,
            font,
            color,
            r.x,
            y,
            r.w,
            Align::Left,
            shadow.then_some(SHADOW),
        );
    }

    fn hot(&mut self, x: i32, y: i32, w: i32, h: i32, act: Option<Act>, tip: Option<Tip>) {
        let rect = IRect::new(self.o.0 + x, self.o.1 + y, w, h);
        let layer = self.layer;
        self.seq += 1;
        let order = self.seq;
        self.c.spawn((
            ChildOf(self.root),
            Hot {
                rect,
                layer,
                order,
                act,
                tip,
            },
        ));
    }

    fn hover(&mut self, e: Entity, x: i32, y: i32, w: i32, h: i32, frames: Option<(Option<Rect>, Rect)>) {
        let rect = IRect::new(self.o.0 + x, self.o.1 + y, w, h);
        let layer = self.layer;
        let vis = if frames.is_some_and(|(n, _)| n.is_some()) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        self.c
            .entity(e)
            .insert((HoverLook { rect, layer, frames }, vis));
    }

    /// Кнопка свитка `royalfamily/button` (кадры 108×32: обычный, наведённый, нажатый).
    fn button(&mut self, art: &FamilyArt, label: &str, x: i32, y: i32, act: Act) {
        let e = self.image(art.ui("button"), Some([0, 0, 108, 32]), x, y, None, 0.05);
        self.hover(
            e,
            x,
            y,
            108,
            32,
            Some((Some(rect_of([0, 0, 108, 32])), rect_of([108, 0, 108, 32]))),
        );
        let h = self.fonts.height("mon_cor_14");
        self.text(
            label,
            "mon_cor_14",
            LIGHT,
            x,
            y + ((32.0 - h) / 2.0).floor() as i32,
            108,
            Align::Center,
            Some(Color::BLACK),
        );
        self.hot(x, y, 108, 32, Some(act), None);
    }

    /// Текстовая кнопка на тёмной плашке (окно семьи).
    fn plate(&mut self, label: &str, x: i32, y: i32, w: i32, act: Act, tip: Option<Tip>) {
        let e = self.fill(Color::srgba(0.85, 0.70, 0.35, 0.25), x, y, w, 20, 0.04);
        self.hover(e, x, y, w, 20, None);
        self.fill(Color::srgba(0.05, 0.05, 0.04, 0.75), x, y, w, 20, 0.03);
        self.outline(Color::srgb(0.62, 0.50, 0.26), x, y, w, 20, 0.05);
        let h = self.fonts.height("mon_cor_14");
        self.text(
            label,
            "mon_cor_14",
            LIGHT,
            x,
            y + ((20.0 - h) / 2.0).floor() as i32,
            w,
            Align::Center,
            Some(Color::BLACK),
        );
        self.hot(x, y, w, 20, Some(act), tip);
    }
}

/// Большой герб (67×83) или малый — ячейка атласа `ui/shields_*.png` державы `k`.
fn shield(pen: &mut Pen, cx: &Cx, k: usize, big: bool, x: i32, y: i32, size: Option<Vec2>) {
    let setup = cx.data.world.period(cx.w.period);
    let Some(kd) = setup.kingdoms.get(k) else {
        return;
    };
    let g = if big {
        cx.data.world.shield_atlas.big
    } else {
        cx.data.world.shield_atlas.small
    };
    let (cw, ch) = (g.cell[0] as i32, g.cell[1] as i32);
    let cols = g.cols.max(1) as i32;
    let i = kd.shield as i32;
    let img = if big {
        cx.art.shields_big.clone()
    } else {
        cx.art.shields_small.clone()
    };
    pen.image(img, Some([(i % cols) * cw, (i / cols) * ch, cw, ch]), x, y, size, 0.1);
}

/// Портрет короля или королевы в рамке `kingframe`.
fn big_portrait(pen: &mut Pen, cx: &Cx, m: &Member, r: IRect) {
    pen.image(
        cx.art.large.clone(),
        Some(portrait_src(m.portrait, true)),
        r.x + HOLE.x,
        r.y + HOLE.y,
        Some(Vec2::new(HOLE.w as f32, HOLE.h as f32)),
        0.0,
    );
    pen.image(cx.art.ui("kingframe"), None, r.x, r.y, None, 0.05);
}

/// Значок службы 33×33: профессия при дворе, «без службы», пленник.
fn job_icon(pen: &mut Pen, cx: &Cx, m: &Member, x: i32, y: i32) {
    let w = cx.w;
    let (Some(post), Some(kn)) = (w.member_post(cx.p, m.id), w.member_knight(cx.p, m.id)) else {
        return;
    };
    let name = cx.name(&m.name, "base");
    let king = cx.fam().is_king(m.id);
    let tags = Tags {
        kingdom: Some(cx.p),
        king_name: Some(m.name.clone()),
        ..Default::default()
    };
    if matches!(kn.task, Task::Imprisoned { .. }) {
        pen.image(cx.art.ui("ico_prisoner"), Some([0, 0, 33, 33]), x, y, None, 0.1);
        pen.hot(
            x,
            y,
            33,
            33,
            None,
            Tip::new("В плену.", format!("{name} томится в чужой тюрьме.")),
        );
        return;
    }
    match post {
        Post::Court(_) => {
            let row = cx
                .art
                .action_row(&format!("promote_{}", profession_key(kn.profession)));
            if let Some(row) = row {
                pen.image(cx.art.actions.clone(), Some([0, row * 33, 33, 33]), x, y, None, 0.1);
            }
            let what = if king {
                cx.fill("ui_help;btn_rfw_kingjob_d", &tags)
            } else {
                format!("Это профессия, которую избрал для себя {name}.")
            };
            pen.hot(
                x,
                y,
                33,
                33,
                Some(Act::Job(m.id)),
                Tip::new(
                    format!(
                        "{} {}",
                        cx.fill("ui_help;btn_rfw_kingjob", &tags),
                        cap_first(&cx.kt.work_title(kn, "base"))
                    ),
                    format!(
                        "{what} Служит при дворе без жалованья. Щелкните, чтобы отозвать со службы — место при дворе освободится."
                    ),
                ),
            );
        }
        Post::Reserve(_) => {
            pen.image(cx.art.ui("ico_nojob"), None, x, y, None, 0.1);
            pen.hot(
                x,
                y,
                33,
                33,
                Some(Act::Job(m.id)),
                Tip::new(
                    cx.fill("ui_help;btn_rfw_princejob", &tags),
                    format!(
                        "Щелкните, чтобы {name} получил посвящение в рыцари и место при дворе. Служба бесплатна; звёзды профессии — по таланту."
                    ),
                ),
            );
        }
    }
}

/// Меню профессий у члена семьи в резерве: шесть значков `promote_*`.
fn assign_menu(pen: &mut Pen, cx: &Cx, m: &Member, x: i32, y: i32) {
    pen.layer = 1;
    let n = Profession::ALL.len() as i32;
    let w = n * 36 + 6;
    pen.fill(Color::srgba(0.05, 0.05, 0.04, 0.92), x, y, w, 42, 0.3);
    pen.outline(Color::srgb(0.62, 0.50, 0.26), x, y, w, 42, 0.31);
    pen.hot(x, y, w, 42, None, None);
    let free = !cx.w.kingdoms[cx.p].court.is_full();
    for (i, prof) in Profession::ALL.into_iter().enumerate() {
        let key = format!("promote_{}", profession_key(prof));
        let (ix, iy) = (x + 5 + i as i32 * 36, y + 5);
        if let Some(row) = cx.art.action_row(&key) {
            let state = if free { 0 } else { 3 };
            let e = pen.image(cx.art.actions.clone(), Some([state * 33, row * 33, 33, 33]), ix, iy, None, 0.35);
            if free {
                pen.hover(
                    e,
                    ix,
                    iy,
                    33,
                    33,
                    Some((Some(rect_of([0, row * 33, 33, 33])), rect_of([33, row * 33, 33, 33]))),
                );
            }
        }
        let title = cx
            .kt
            .text(&format!("ui_help;{key}"))
            .unwrap_or(&key)
            .replace("Нанять", "Назначить");
        let stars = service_stars(&m.talents, prof);
        let body = if !free {
            "Все места при дворе заняты.".to_string()
        } else if prof == Profession::Marshal {
            format!(
                "Бесплатно. Уровень полководца — по Стратегии ({}).",
                m.talent(Talent::Warfare)
            )
        } else {
            format!("Бесплатно. Звёзд профессии: {stars} (по таланту).")
        };
        pen.hot(
            ix,
            iy,
            33,
            33,
            free.then_some(Act::Assign(m.id, prof)),
            Tip::new(title, body),
        );
    }
    pen.layer = 0;
}

/// Звёзды `royalfamily/star` (кадр 13×12: серая / золотая).
fn stars(pen: &mut Pen, cx: &Cx, n: u8, x: i32, y: i32) {
    for s in 0..3u8 {
        let fy = if s < n { 12 } else { 0 };
        pen.image(cx.art.star.clone(), Some([0, fy, 13, 12]), x + 13 * s as i32, y, None, 0.1);
    }
}

fn draw_window(pen: &mut Pen, cx: &Cx, ui: &FamilyUi) {
    let f = cx.fam();
    let k = cx.p;
    let titles = cx.titles(k);
    let tg_king = Tags {
        kingdom: Some(k),
        title: Some(titles.king.clone()),
        ..Default::default()
    };

    // король
    if let Some(king) = &f.king {
        big_portrait(pen, cx, king, KING);
        let mut body = cx.fill("ui_help;btn_rfw_king_d", &tg_king);
        if f.reigns > 0 {
            body += &format!(" Смен правителя за игру: {}.", f.reigns);
        }
        pen.hot(
            KING.x,
            KING.y,
            KING.w,
            KING.h,
            None,
            Tip::new(cx.fill("ui_help;btn_rfw_king", &tg_king), body),
        );
        pen.label(cx.name(&king.name, "base"), "mon_cor_14", LIGHT, KING_NAME, true);
        pen.label(cx.king_title(k, "cap"), "arial_10", GREY, KING_TITLE, false);
        let full = fill_tags(
            cx.ft
                .text("royalfamilywnd;name_of_kingdom_full")
                .unwrap_or("<KINGHOOD> <KINGDOM>"),
            |n, c| cx.tag(&tg_king, n, c),
        );
        pen.label(full, "arial_10", GREY, KINGDOM_NAME, false);
        let age_lbl = cx
            .ft
            .text("royalfamilywnd;king_age")
            .unwrap_or("Возраст:")
            .to_owned();
        pen.label(age_lbl.clone(), "arial_10", GREY, KING_AGE, false);
        let dx = pen.fonts.measure("arial_10", &age_lbl).ceil() as i32 + 4;
        pen.label(
            cx.age(king, "cap"),
            "arial_10",
            LIGHT,
            IRect::new(KING_AGE.x + dx, KING_AGE.y, KING_AGE.w - dx, KING_AGE.h),
            false,
        );
        pen.hot(
            KING_AGE.x,
            KING_AGE.y + 4,
            KING_AGE.w,
            16,
            None,
            Tip::new(
                cx.fill("ui_help;btn_rfw_kingage", &tg_king),
                cx.fill("ui_help;btn_rfw_kingage_d", &tg_king),
            ),
        );
        // [king_skills]: пять талантов, звёзды с x 70 (у длинного названия — сразу за ним)
        for t in Talent::ALL {
            let i = t.index();
            let y = SKILLS.1 + 15 * i as i32;
            let name = cx.talent_name(i);
            let sx = 70.max(pen.fonts.measure("notices", &name).ceil() as i32 + 4);
            pen.text(name, "notices", SKILL, SKILLS.0, y - 1, 170, Align::Left, Some(SHADOW));
            let n = king.talent(t);
            stars(pen, cx, n, SKILLS.0 + sx, y + 2);
            let tt = cx.ft.talents.get(i);
            pen.hot(
                SKILLS.0,
                y,
                sx + 39,
                15,
                None,
                Tip::new(
                    format!(
                        "{} ({} из 3)",
                        tt.map_or_else(|| cx.talent_name(i), |t| t.tip.clone()),
                        n
                    ),
                    format!(
                        "{}\n{}",
                        tt.map_or("", |t| t.descr.as_str()),
                        cx.talent_effect(t, n)
                    ),
                ),
            );
        }
        job_icon(pen, cx, king, KING_JOB.x, KING_JOB.y);
        if ui.assign == Some(king.id) {
            assign_menu(pen, cx, king, KING_JOB.x + 36, KING_JOB.y);
        }
    } else {
        pen.label("Престол пуст", "mon_cor_14", LIGHT, KING_NAME, true);
    }

    // королева
    match (&f.queen, &f.king) {
        (Some(q), _) => {
            big_portrait(pen, cx, q, QUEEN);
            let tg = Tags {
                kingdom: Some(k),
                name: Some(q.name.clone()),
                title: Some(titles.queen.clone()),
                spouse_kingdom: q.origin,
                ..Default::default()
            };
            pen.hot(
                QUEEN.x,
                QUEEN.y,
                QUEEN.w,
                QUEEN.h,
                None,
                Tip::new(
                    cx.fill("ui_help;btn_rfw_queen", &tg),
                    format!(
                        "{}\nТаланты: {}.",
                        cx.fill("ui_help;btn_rfw_queen_d", &tg),
                        cx.talents_line(q)
                    ),
                ),
            );
            pen.label(cx.name(&q.name, "base"), "mon_cor_14", LIGHT, QUEEN_NAME, true);
            pen.label(
                format!("{} {}", cx.ft.title(&titles.queen, "cap"), cx.kingdom(k, "gen")),
                "mon_cor_12",
                LIGHT,
                QUEEN_TITLE,
                true,
            );
            if let Some(o) = q.origin {
                shield(
                    pen,
                    cx,
                    o,
                    true,
                    QUEEN_SHIELD.x + 3,
                    QUEEN_SHIELD.y,
                    None,
                );
                // «<NAME>, <TITLE> <SPOUSEKINGDOM:gen>, родом из <KINGDOM:gen>»: держава мужа и родина
                let tg_shield = Tags {
                    kingdom: Some(o),
                    spouse_kingdom: Some(k),
                    ..tg.clone()
                };
                pen.hot(
                    QUEEN_SHIELD.x,
                    QUEEN_SHIELD.y,
                    QUEEN_SHIELD.w,
                    QUEEN_SHIELD.h,
                    None,
                    Tip::new(
                        cx.fill("ui_help;btn_rfw_queenshield", &tg_shield),
                        cx.fill("ui_help;btn_rfw_queenshield_d", &tg_shield),
                    ),
                );
            }
        }
        (None, Some(king)) => {
            pen.label("Король не женат", "mon_cor_14", LIGHT, QUEEN_NAME, true);
            pen.plate(
                "Жениться…",
                QUEEN_NAME.x,
                QUEEN_TITLE.y + 6,
                120,
                Act::Marry(king.id),
                Tip::new(
                    "Королевская свадьба",
                    "Выбрать невесту из принцесс других держав. Без брака детей не будет; через 10 минут после коронации холостой король женится на аристократке сам.",
                ),
            );
        }
        (None, None) => {}
    }

    // плашка претензий на титул (Q19)
    pen.hot(
        CLAIM.x,
        CLAIM.y,
        CLAIM.w,
        CLAIM.h,
        Some(Act::ClaimTitle),
        Tip::new(
            cx.ft
                .text("royalfamilywnd;claim")
                .unwrap_or("Заявить о своих правах"),
            "Заявить права на корону империи: голосуют семь сильнейших держав, нужно единогласие. Выборщик «за», если наберёт к нам 12 очков: родство +5, союз +2, одна вера +3, вассал +10, отношения до +5, сила и земли до +5 каждое; война с ним −20. Провал — выборщики объявят нам войну.",
        ),
    );

    // дети
    let sons: Vec<&Member> = f.sons().take(3).collect();
    let girls: Vec<&Member> = f.daughters().take(3).collect();
    for (i, m) in sons.iter().enumerate() {
        child_row(pen, cx, m, SONS[i], ui);
    }
    for (i, m) in girls.iter().enumerate() {
        child_row(pen, cx, m, GIRLS[i], ui);
    }

    if let Some((s, _)) = &ui.msg {
        pen.text(s.clone(), "mon_cor_14", GOLD, 124, 228, 600, Align::Center, Some(Color::BLACK));
    }
}

/// Место ребёнка (`son_N` / `girl_N`, 350×80): портрет, имя и возраст, звёзды талантов, супруг(а),
/// служба (сыновья), корона наследника (сыновья), «Брак…».
fn child_row(pen: &mut Pen, cx: &Cx, m: &Member, (hx, hy): (i32, i32), ui: &FamilyUi) {
    let f = cx.fam();
    let k = cx.p;
    let son = m.sex == Sex::Male;
    let title_key = if son { "prince" } else { "princess" };
    let tg = Tags {
        kingdom: Some(k),
        name: Some(m.name.clone()),
        title: Some(title_key.into()),
        ..Default::default()
    };
    // портрет: [pic] 17,7 57×70; младенец — `baby` 42×51 посередине
    let (px, py) = (hx + 17, hy + 7);
    if m.grown {
        pen.image(
            cx.art.portraits.clone(),
            Some(portrait_src(m.portrait, false)),
            px + 3,
            py + 3,
            None,
            0.0,
        );
        pen.outline(Color::srgb(0.16, 0.14, 0.10), px + 3, py + 3, 50, 63, 0.05);
    } else {
        pen.image(cx.art.ui("baby"), None, px + (57 - 42) / 2, py + (70 - 51) / 2, None, 0.0);
    }
    let age = cx.age(m, "base");
    let (tip_t, tip_d) = if !m.grown {
        (
            cx.fill("ui_help;btn_rfw_baby", &tg),
            cx.fill("ui_help;btn_rfw_baby_d", &tg),
        )
    } else if son {
        (
            cx.fill("ui_help;btn_rfw_prince", &tg),
            cx.fill("ui_help;btn_rfw_prince_d", &tg),
        )
    } else {
        (
            cx.fill("ui_help;btn_rfw_princess", &tg),
            cx.fill("ui_help;btn_rfw_princess_d", &tg),
        )
    };
    let tip = Tip::new(
        tip_t,
        format!(
            "{tip_d}\nВозраст: {age}. Таланты: {}.",
            cx.talents_line(m)
        ),
    );
    pen.hot(px, py, 57, 70, son.then_some(Act::Heir(m.id)), tip);

    // корона наследника слева от места сына
    if son {
        let (cx0, cy0) = (hx + HEIR_DX, hy + HEIR_DY);
        let heir = f.heir == Some(m.id);
        if heir {
            pen.image(cx.art.ui("king_crown"), None, cx0, cy0, None, 0.1);
        }
        pen.hot(
            cx0,
            cy0 + 8,
            56,
            34,
            Some(Act::Heir(m.id)),
            Tip::new(
                if heir {
                    "Наследник престола"
                } else {
                    "Назначить наследником"
                },
                if heir {
                    "Этот принц унаследует трон. Щелкните, чтобы снять выбор: тогда трон перейдёт старшему из сыновей."
                } else {
                    "Щелкните, чтобы назначить принца наследником престола. Без назначения трон переходит старшему из взрослых сыновей; если сыновей нет — спор рыцарей двора и смута."
                },
            ),
        );
    }

    // имя (proposal) и возраст
    let name = cx.name(&m.name, "base");
    pen.text(name.clone(), "proposal", LIGHT, hx + 76, hy + 7, 240, Align::Left, Some(SHADOW));
    let nw = pen.fonts.measure("proposal", &name).ceil() as i32;
    pen.text(
        format!(", {age}"),
        "arial_10b",
        SPOUSE,
        hx + 76 + nw + 1,
        hy + 10,
        200,
        Align::Left,
        Some(SHADOW),
    );
    // звёзды пяти талантов
    for t in Talent::ALL {
        let i = t.index() as i32;
        let x = hx + 76 + i * 46;
        let n = m.talent(t);
        stars(pen, cx, n, x, hy + 27);
        pen.hot(
            x,
            hy + 25,
            42,
            15,
            None,
            Tip::new(
                format!("{}: {} из 3", cx.talent_name(t.index()), n),
                "Талант члена семьи. Взойдя на трон, он станет талантом короля; на службе при дворе даёт звёзды профессии.",
            ),
        );
    }
    // супруг(а): [married] 76,23 → здесь ниже звёзд: 76,44 и 76,60 (`wife_name`, `wife_kingdom`)
    if let Some(s) = &m.spouse {
        let lbl = cx
            .ft
            .text("royalfamilywnd;married2")
            .unwrap_or("Супруг/Супруга:")
            .to_owned();
        let lw = pen.fonts.measure("arial_10b", &lbl).ceil() as i32 + 4;
        pen.text(lbl, "arial_10b", SPOUSE, hx + 76, hy + 46, 200, Align::Left, Some(SHADOW));
        pen.text(
            cx.name(&s.name, "base"),
            "proposal",
            LIGHT,
            hx + 76 + lw,
            hy + 42,
            200,
            Align::Left,
            Some(SHADOW),
        );
        let from = match s.kingdom {
            Some(o) => fill_tags(
                cx.ft
                    .text("royalfamilywnd;name_of_kingdom")
                    .unwrap_or("из <KINGDOM:gen>"),
                |n, c| cx.tag(&Tags { kingdom: Some(o), ..Default::default() }, n, c),
            ),
            None => cx
                .ft
                .text("royalfamilywnd;noble_woman")
                .unwrap_or("Аристократка")
                .to_owned(),
        };
        pen.text(from, "arial_10b", SPOUSE, hx + 76, hy + 61, 200, Align::Left, Some(SHADOW));
        if let Some(o) = s.kingdom {
            shield(pen, cx, o, false, hx + 290, hy + 44, Some(Vec2::new(27.0, 33.0)));
            let tg_sp = Tags {
                spouse_name: Some(s.name.clone()),
                spouse_title: Some(if son { "princess".into() } else { cx.titles(o).king }),
                spouse_kingdom: Some(o),
                ..tg.clone()
            };
            let (t_key, d_key) = if son {
                ("ui_help;btn_rfw_princemarried", "ui_help;btn_rfw_princemarried_d")
            } else {
                ("ui_help;btn_rfw_princessmarried", "ui_help;btn_rfw_princessmarried_d")
            };
            pen.hot(
                hx + 76,
                hy + 42,
                250,
                36,
                None,
                Tip::new(
                    cx.fill(t_key, &tg_sp),
                    format!(
                        "{} Дома в родстве: отношения +100, голос на выборах +5{}.",
                        cx.fill(d_key, &tg_sp),
                        if son { "" } else { ", шпионам там +10 %" }
                    ),
                ),
            );
        }
    } else if m.grown {
        let (t_key, d_key) = if son {
            ("ui_help;btn_rfw_princename", "ui_help;btn_rfw_princename_d")
        } else {
            ("ui_help;btn_rfw_princessname", "ui_help;btn_rfw_princessname_d")
        };
        pen.plate(
            "Брак…",
            hx + 76,
            hy + 48,
            90,
            Act::Marry(m.id),
            Tip::new(
                cx.fill(t_key, &tg),
                format!(
                    "{} Щелкните, чтобы выбрать {} из семей других держав.",
                    cx.fill(d_key, &tg),
                    if son { "невесту" } else { "жениха" }
                ),
            ),
        );
    }
    // служба (сыновья, вошедшие в возраст): [job] 0,0 33×33
    if son && m.grown {
        job_icon(pen, cx, m, hx, hy);
        if ui.assign == Some(m.id) {
            assign_menu(pen, cx, m, hx + 36, hy + 2);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// свитки
// ---------------------------------------------------------------------------------------------

/// Подложка свитка: затемнение экрана, `msg_back`, заголовок, иллюстрация. Возвращает y начала текста.
fn scroll_frame(pen: &mut Pen, cx: &Cx, title: &str, ill: Option<&str>) -> i32 {
    pen.layer = 2;
    pen.fill(Color::srgba(0.0, 0.0, 0.0, 0.35), -SCROLL.x, -SCROLL.y, 1024, 768, 0.0);
    pen.image(cx.art.ui("msg_back"), None, 0, 0, None, 0.01);
    // весь экран — модальный слой: щелчки мимо свитка никуда не уходят
    pen.hot(-SCROLL.x, -SCROLL.y, 1024, 768, None, None);
    let y = pen.text(title, "msg_title", INK, 34, 30, 446, Align::Center, None);
    if let Some(ill) = ill {
        pen.image(cx.art.ui(ill), None, ILL.0, ILL.1, None, 0.02);
        pen.outline(Color::srgb(0.30, 0.25, 0.15), ILL.0, ILL.1, 212, 299, 0.03);
    }
    y.max(62) + 6
}

/// Претензия родственного дома: «да» / «нет», последствия — в подсказке (`*_d_<отношение>`).
fn draw_claim(pen: &mut Pen, cx: &Cx, c: &PendingClaim) {
    let tg = Tags {
        claim: Some(c.claimant),
        split: Some(c.split),
        realms: c.provinces.clone(),
        kingdom: Some(cx.p),
        ..Default::default()
    };
    let ill = if c.by_player {
        "ill_declare_war"
    } else {
        "ill_lost_castle"
    };
    let mut y = scroll_frame(pen, cx, &cx.fill("claim;title", &tg), Some(ill));
    let n = c.provinces.len().clamp(1, 3);
    let (sub, lead, q, yes, no) = if c.by_player {
        ("claim;user_t", "claim;user", format!("claim;user_{n}"), "claim;user_yes", "claim;user_no")
    } else {
        ("claim;ai_t", "claim;ai", format!("claim;ai_{n}"), "claim;ai_yes", "claim;ai_no")
    };
    y = pen.text(cx.fill(sub, &tg), "mon_cor_14", INK_RED, COL_X, y, COL_W, Align::Left, None) + 6;
    y = pen.text(cx.fill(lead, &tg), "msg_body", INK, COL_X, y, COL_W, Align::Left, None) + 4;
    y = pen.text(cx.fill(&q, &tg), "msg_body", INK, COL_X, y, COL_W, Align::Left, None) + 10;
    let h = pen.fonts.height("msg_body");
    for (ans, key) in [(true, yes), (false, no)] {
        let s = format!("— {}", cx.fill(key, &tg));
        let lines = pen.lines(&s, "msg_body", COL_W as f32);
        let bh = (lines as f32 * h).ceil() as i32 + 6;
        let e = pen.fill(Color::srgba(0.55, 0.40, 0.15, 0.30), COL_X - 4, y - 3, COL_W + 8, bh, 0.04);
        pen.hover(e, COL_X - 4, y - 3, COL_W + 8, bh, None);
        pen.text(s, "msg_body", INK_RED, COL_X, y, COL_W, Align::Left, None);
        let d = format!("{key}_d_{}", c.stance.text_suffix());
        pen.hot(
            COL_X - 4,
            y - 3,
            COL_W + 8,
            bh,
            Some(Act::Claim(ans)),
            Tip::new(if ans { "Да" } else { "Нет" }, cx.fill(&d, &tg)),
        );
        y += bh + 8;
    }
}

/// Диалог брака: кандидаты другого пола из семей других держав (короли — первыми).
fn draw_marry(pen: &mut Pen, cx: &Cx, m: MemberId, page: usize, ui: &FamilyUi) {
    let w = cx.w;
    let Some(me) = cx.fam().member(m) else {
        return;
    };
    let mut cands = w.marriage_candidates(cx.p, m);
    cands.sort_by_key(|&(o, id)| (!cx.fam_of(o).is_king(id), cx.kingdom(o, "base")));
    let mut y = scroll_frame(pen, cx, "Королевская свадьба", Some("ill_king_marries"));
    let me_name = cx.name(&me.name, "base");
    y = pen.text(
        if cands.is_empty() {
            format!("Для {} нет пары: во всех державах нет свободных женихов и невест.", cx.name(&me.name, "gen"))
        } else {
            format!(
                "Кого выберет {me_name}? Брак роднит дома: отношения +100, голос на выборах +5. Держава может отказать.",
            )
        },
        "msg_body",
        INK,
        COL_X,
        y,
        COL_W,
        Align::Left,
        None,
    ) + 6;
    // строки — до вести (BTN_Y − 22) и кнопок
    let per_page = (((BTN_Y - 24 - y) / MARRY_ROW).max(1) as usize).min(MARRY_PAGE);
    let pages = cands.len().div_ceil(per_page).max(1);
    let page = page.min(pages - 1);
    for &(o, id) in cands.iter().skip(page * per_page).take(per_page) {
        let Some(c) = cx.fam_of(o).member(id) else {
            continue;
        };
        let e = pen.fill(Color::srgba(0.55, 0.40, 0.15, 0.30), COL_X - 4, y - 1, COL_W + 8, 30, 0.04);
        pen.hover(e, COL_X - 4, y - 1, COL_W + 8, 30, None);
        shield(pen, cx, o, false, COL_X, y, Some(Vec2::new(22.0, 27.0)));
        let title = cx.ft.title(&cx.member_title_key(o, c), "base");
        pen.text(
            format!("{}, {title}", cx.name(&c.name, "base")),
            "msg_body",
            INK_RED,
            COL_X + 28,
            y - 1,
            COL_W - 28,
            Align::Left,
            None,
        );
        pen.text(
            format!("{} · {}", cx.kingdom(o, "base"), cx.age(c, "base")),
            "arial_10",
            INK,
            COL_X + 28,
            y + 15,
            COL_W - 28,
            Align::Left,
            None,
        );
        pen.hot(
            COL_X - 4,
            y - 1,
            COL_W + 8,
            30,
            Some(Act::Propose(m, o, id)),
            Tip::new(
                format!("{}, {title} {}", cx.name(&c.name, "base"), cx.kingdom(o, "gen")),
                format!(
                    "Таланты: {}.\nВойна с этой державой — отказ наверняка; согласие зависит от силы державы, числа провинций и Политики короля.",
                    cx.talents_line(c)
                ),
            ),
        );
        y += MARRY_ROW;
    }
    if let Some((s, _)) = &ui.msg {
        pen.text(s.clone(), "mon_cor_14", INK_RED, COL_X, BTN_Y - 22, COL_W, Align::Center, None);
    }
    let mut x = 80;
    if pages > 1 {
        pen.button(cx.art, "Назад", x, BTN_Y, Act::Page(page.saturating_sub(1)));
        x += 116;
        pen.button(cx.art, "Далее", x, BTN_Y, Act::Page((page + 1).min(pages - 1)));
        x += 116;
    }
    let close = cx
        .ft
        .text("royalfamilywnd;close")
        .unwrap_or("Закрыть")
        .replace('&', "");
    pen.button(cx.art, &close, x.max(SCROLL.w - 108 - 80), BTN_Y, Act::Close);
}

/// Весть семьи (одна или несколько с тем же временем — одним свитком).
fn draw_notice(pen: &mut Pen, cx: &Cx, group: &[&FamilyEvent]) {
    let mut title = String::new();
    let mut ill = None;
    let mut paras = Vec::new();
    for e in group {
        let (t, body, i) = notice_text(cx, e);
        if title.is_empty() {
            title = t;
        }
        ill = ill.or(i);
        // одинаковые вести одного мгновения (двойня, отладочные клавиши) — одним абзацем
        if !body.is_empty() && !paras.contains(&body) {
            paras.push(body);
        }
    }
    let y = scroll_frame(pen, cx, &title, ill);
    let (x, w) = if ill.is_some() {
        (COL_X, COL_W)
    } else {
        (48, SCROLL.w - 96)
    };
    pen.text(paras.join("\n\n"), "msg_body", INK, x, y, w, Align::Left, None);
    let close = cx
        .ft
        .text("royalfamilywnd;close")
        .unwrap_or("Закрыть")
        .replace('&', "");
    pen.button(cx.art, &close, (SCROLL.w - 108) / 2, BTN_Y, Act::NoticeOk);
}

/// Заголовок, текст и иллюстрация вести. Строки — из `family*.ini` / `claim;2.ini`; где строк в 1.05
/// нет (свадьба детей, смерть ребёнка, шпион на троне) — свои, помечены в `docs/SIM-FAMILY.md`.
fn notice_text(cx: &Cx, e: &FamilyEvent) -> (String, String, Option<&'static str>) {
    let p = cx.p;
    let kt = |k: usize| Tags {
        kingdom: Some(k),
        ..Default::default()
    };
    match e {
        FamilyEvent::Born { kingdom, sex, .. } => {
            let key = if *sex == Sex::Male { "family;prince_born" } else { "family;princess_born" };
            (
                cx.fill(&format!("{key}_t"), &kt(*kingdom)),
                cx.fill(key, &kt(*kingdom)),
                Some("ill_born_child"),
            )
        }
        FamilyEvent::Grown { kingdom, sex, name, .. } => {
            let (key, title, ill) = if *sex == Sex::Male {
                ("family;prince_grown", "prince", "ill_grown_prince")
            } else {
                ("family;princess_grown", "princess", "ill_grown_princess")
            };
            let tg = Tags {
                kingdom: Some(*kingdom),
                name: Some(name.clone()),
                title: Some(title.into()),
                ..Default::default()
            };
            (cx.fill(&format!("{key}_t"), &tg), cx.fill(key, &tg), Some(ill))
        }
        FamilyEvent::Infertile { kingdom, king } => {
            let tg = Tags {
                kingdom: Some(*kingdom),
                king_name: Some(king.clone()),
                ..Default::default()
            };
            (
                cx.fill("family;king_infertile_t", &tg),
                cx.fill("family;king_infertile", &tg),
                None,
            )
        }
        FamilyEvent::Married { a, b: None, groom, .. } => {
            let tg = Tags {
                kingdom: Some(*a),
                name: Some(groom.clone()),
                title: Some(cx.titles(*a).king),
                ..Default::default()
            };
            (
                cx.fill("family;automarry_t", &tg),
                cx.fill("family;automarry", &tg),
                Some("ill_king_marries"),
            )
        }
        FamilyEvent::Married { a, b: Some(b), groom, bride, king } => {
            // строк о браке детей в 1.05 нет (женитьба — через дипломатию): своя
            let groom_title = if *king { cx.king_title(*a, "base") } else { cx.ft.title("prince", "base") };
            let bride_title = cx.ft.title("princess", "base");
            let other = if *a == p { *b } else { *a };
            (
                "Королевская свадьба".into(),
                format!(
                    "{}, {groom_title} {}, и {}, {bride_title} {}, обвенчались. Отныне наш дом в родстве с {}: отношения +100, голос на выборах +5.",
                    cx.name(groom, "base"),
                    cx.kingdom(*a, "gen"),
                    cx.name(bride, "base"),
                    cx.kingdom(*b, "gen"),
                    cx.kingdom(other, "inst"),
                ),
                Some("ill_king_marries"),
            )
        }
        FamilyEvent::KingDied { kingdom, king, cause } => {
            let tg = Tags {
                kingdom: Some(*kingdom),
                king_name: Some(king.clone()),
                ..Default::default()
            };
            let (t, body, ill) = match cause {
                DeathCause::Age => {
                    let n = king.bytes().map(usize::from).sum::<usize>();
                    let text = cx.ft.text_variant("family;king_dies", n).unwrap_or("");
                    ("family;king_dies_t", cx.fill_text(text, &tg), None)
                }
                DeathCause::Battle => (
                    "family;king_dead_t",
                    cx.fill("family;king_dead_battle", &tg),
                    Some("ill_king_killed_in_battle"),
                ),
                _ => ("family;king_dead_t", cx.fill("family;king_dead", &tg), None),
            };
            (cx.fill(t, &tg), body, ill)
        }
        FamilyEvent::Crowned { kingdom, king, title, how } => {
            let key = match how {
                Accession::OnlySon => "family;inh_1prince",
                Accession::Eldest => "family;inh_prince_right",
                Accession::Heir => "family;inh_prince_small",
                Accession::Noble => "family;inh_noble",
                Accession::Random => "family;inh_random",
            };
            let tg = Tags {
                kingdom: Some(*kingdom),
                heir_name: Some(king.clone()),
                heir_title: Some("knight".into()),
                title: Some(title.clone()),
                ..Default::default()
            };
            (
                format!("Новый {}", cx.ft.title(title, "base")),
                cx.fill(key, &tg),
                None,
            )
        }
        FamilyEvent::BrothersRebel { kingdom, names } => {
            let key = if names.len() > 1 { "family;prince2_rebel" } else { "family;prince1_rebel" };
            let tg = Tags {
                kingdom: Some(*kingdom),
                brothers: names.clone(),
                ..Default::default()
            };
            ("Мятеж принцев".into(), cx.fill(key, &tg), Some("ill_rebel_appear"))
        }
        FamilyEvent::Spinoff { kingdom, provinces } => {
            let total = cx.w.provinces.len().max(1);
            let spin_key = spinoff_text_key(provinces.len(), provinces.len() * 2 > total);
            let tg = Tags {
                kingdom: Some(*kingdom),
                realms: provinces.clone(),
                ..Default::default()
            };
            let tg = Tags {
                spinoff: Some(cx.fill(spin_key, &tg)),
                ..tg
            };
            ("Смута".into(), cx.fill("family;spinoff", &tg), Some("ill_lost_castle"))
        }
        FamilyEvent::ChildDied { kingdom, name } => {
            let girl = name.ends_with(".f");
            (
                "Траур в королевской семье".into(),
                format!(
                    "{} {}, {} {}, {}.",
                    if girl { "Умерла" } else { "Умер" },
                    cx.ft.title(if girl { "princess" } else { "prince" }, "base"),
                    cx.name(name, "base"),
                    cx.kingdom(*kingdom, "gen"),
                    if girl { "да покоится она с миром" } else { "да покоится он с миром" }
                ),
                None,
            )
        }
        FamilyEvent::Claim { claimant, split, provinces, stance, by_player, outcome } => {
            let tg = Tags {
                claim: Some(*claimant),
                split: Some(*split),
                realms: provinces.clone(),
                ..Default::default()
            };
            let s = stance.result_suffix();
            let key = match (by_player, outcome) {
                (true, Some(ClaimOutcome::Dropped)) => format!("claim;playerclaim_no_{s}"),
                (true, Some(ClaimOutcome::Yielded)) => format!("claim;aigive_yes_{s}"),
                (true, _) => format!("claim;aigive_no_{s}"),
                (false, Some(ClaimOutcome::Dropped)) => "claim;aiclaim_no".into(),
                (false, Some(ClaimOutcome::Yielded)) => format!("claim;playergive_yes_{s}"),
                (false, _) => format!("claim;playergive_no_{s}"),
            };
            (cx.fill("claim;title", &tg), cx.fill(&key, &tg), None)
        }
        FamilyEvent::SpyCrowned { kingdom, spy_owner } => (
            "Шпион на троне".into(),
            if *spy_owner == p {
                format!(
                    "Наш шпион взошёл на трон {}: держава стала нашей марионеткой.",
                    cx.kingdom(*kingdom, "gen")
                )
            } else {
                format!(
                    "На трон {} взошёл шпион {}: держава стала их марионеткой.",
                    cx.kingdom(*kingdom, "gen"),
                    cx.kingdom(*spy_owner, "gen")
                )
            },
            None,
        ),
        FamilyEvent::Relation { .. } => (String::new(), String::new(), None),
    }
}

// ---------------------------------------------------------------------------------------------
// сборка, наведение, подсказки
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn family_rebuild(
    mut commands: Commands,
    open: Res<OpenWindows>,
    ui: Res<FamilyUi>,
    data: Option<Res<GameData>>,
    fonts: Option<Res<Fonts>>,
    art: Res<FamilyArt>,
    ft: Option<Res<FamilyTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    win_root: Single<Entity, (With<WinRoot>, Without<DialogRoot>)>,
    dlg_root: Single<Entity, (With<DialogRoot>, Without<WinRoot>)>,
    wins: Query<(Entity, &UiWindow)>,
    claim_hover: Query<(), With<ClaimHover>>,
) {
    let (Some(data), Some(fonts), Some(ft), Some(kt), Some(tables), Some(world)) =
        (data, fonts, ft, kt, tables, world)
    else {
        return;
    };
    // подсветка плашки претензий — под подписью окна (подписи `.in2` на z +0.3 окна)
    if claim_hover.is_empty()
        && let Some((e, w)) = wins.iter().find(|(_, w)| w.kind == WinKind::Dynasty)
    {
        commands.spawn((
            ChildOf(e),
            ClaimHover,
            Sprite {
                image: art.ui("claim_but"),
                rect: Some(rect_of([283, 0, 283, 53])),
                ..default()
            },
            Anchor::TOP_LEFT,
            Transform::from_xyz(CLAIM.x as f32, -(CLAIM.y as f32), 0.2),
            HoverLook {
                rect: CLAIM.offset(w.rect.x, w.rect.y),
                layer: 0,
                frames: None,
            },
            Visibility::Hidden,
        ));
    }
    if !(open.is_changed()
        || ui.is_changed()
        || world.is_changed()
        || ft.is_added()
        || kt.is_added()
        || fonts.is_added()
        || art.is_changed())
    {
        return;
    }
    let (win_root, dlg_root) = (*win_root, *dlg_root);
    commands.entity(win_root).despawn_children();
    commands.entity(dlg_root).despawn_children();
    let Some(p) = world.player.filter(|_| world.families_ready()) else {
        return;
    };
    let cx = Cx {
        data: &data,
        w: &world,
        t: &tables,
        ft: &ft,
        kt: &kt,
        art: &art,
        fonts: &fonts,
        p,
    };
    if open.is_open(WinKind::Dynasty)
        && let Some(layout) = data.layout(WinKind::Dynasty.asset())
    {
        let r = WinKind::Dynasty.rect(layout);
        let mut pen = Pen {
            c: &mut commands,
            root: win_root,
            fonts: cx.fonts,
            o: (r.x, r.y),
            layer: 0,
            seq: 0,
        };
        draw_window(&mut pen, &cx, &ui);
    }
    let mut pen = Pen {
        c: &mut commands,
        root: dlg_root,
        fonts: cx.fonts,
        o: (SCROLL.x, SCROLL.y),
        layer: 2,
        seq: 0,
    };
    let f = cx.fam();
    if let Some(c) = f.claims.first() {
        draw_claim(&mut pen, &cx, c);
    } else if let Some(&(ms, _)) = f.notices.first() {
        let group: Vec<&FamilyEvent> = f
            .notices
            .iter()
            .take_while(|(t, _)| *t == ms)
            .map(|(_, e)| e)
            .collect();
        draw_notice(&mut pen, &cx, &group);
    } else if let Some((m, page)) = ui.marry {
        draw_marry(&mut pen, &cx, m, page, &ui);
    }
}

fn family_hover(
    pointer: Res<UiPointer>,
    hots: Query<&Hot>,
    mut looks: Query<(&HoverLook, &mut Sprite, &mut Visibility)>,
) {
    let is_modal = modal(&hots);
    // верхний слой под курсором: подсветка только у него
    let top = pointer.at(Place::Center).and_then(|v| hovered(&hots, v).map(|h| h.layer));
    for (l, mut s, mut vis) in &mut looks {
        let on = pointer.at(Place::Center).is_some_and(|v| l.rect.contains(v.x, v.y))
            && (!is_modal || l.layer >= 2)
            && top.is_none_or(|t| t <= l.layer);
        match l.frames {
            Some((normal, hover)) => match if on { Some(hover) } else { normal } {
                Some(r) => {
                    if s.rect != Some(r) {
                        s.rect = Some(r);
                    }
                    vis.set_if_neq(Visibility::Inherited);
                }
                None => {
                    vis.set_if_neq(Visibility::Hidden);
                }
            },
            None => {
                vis.set_if_neq(if on {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn family_tooltip(
    pointer: Res<UiPointer>,
    hots: Query<&Hot>,
    fonts: Option<Res<Fonts>>,
    tip: Single<(&mut Transform, &mut Visibility), (With<TipRoot>, Without<TipBody>)>,
    mut title: Query<&mut BitmapText, (With<TipTitle>, Without<TipBody>)>,
    mut body: Query<(&mut BitmapText, &mut Transform), (With<TipBody>, Without<TipTitle>, Without<TipRoot>)>,
    mut back: Query<&mut Sprite, With<TipBack>>,
) {
    let Some(fonts) = fonts else { return };
    let (mut tf, mut vis) = tip.into_inner();
    let found = pointer
        .at(Place::Center)
        .and_then(|v| hovered(&hots, v).and_then(|h| h.tip.clone()).map(|t| (t, v)));
    let Some((t, v)) = found else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let wrap = |font: &str, s: &str| -> (f32, f32) {
        if s.is_empty() {
            return (0.0, 0.0);
        }
        fonts.get(font).map_or((TIP_W, 14.0), |f| {
            let lines = f.font.wrap(s, TIP_W);
            let w = lines.iter().map(|l| f.font.measure(l)).fold(0.0, f32::max);
            (w, lines.len() as f32 * fonts.height(font))
        })
    };
    let (tw, th) = wrap("mon_cor_14", &t.title);
    let (bw, bh) = wrap("tooltips", &t.body);
    let gap = if th > 0.0 && bh > 0.0 { 3.0 } else { 0.0 };
    let (w, h) = (tw.max(bw), th + gap + bh);
    let x = (v.x + 16.0).min(1024.0 - w - 12.0);
    let y = if v.y + 24.0 + h > 760.0 {
        (v.y - h - 12.0).max(4.0)
    } else {
        v.y + 24.0
    };
    tf.translation = virtual_to_world(Vec2::new(x, y)).extend(Z_TOOLTIP + 2.0);
    vis.set_if_neq(Visibility::Inherited);
    if let Ok(mut tt) = title.single_mut()
        && tt.text != t.title
    {
        tt.text = t.title.clone();
    }
    if let Ok((mut bt, mut btf)) = body.single_mut() {
        if bt.text != t.body {
            bt.text = t.body.clone();
        }
        let by = -(th + gap);
        if btf.translation.y != by {
            btf.translation.y = by;
        }
    }
    if let Ok(mut s) = back.single_mut() {
        let size = Some(Vec2::new(w + 10.0, h + 7.0));
        if s.custom_size != size {
            s.custom_size = size;
        }
    }
}
