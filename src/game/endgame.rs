//! Концовки, счёт партии, окна сохранения и автосохранение (Q22). Ядро — `sim/endgame.rs` (условия,
//! счётчики, формулы exe); здесь экраны поверх всего (`front.rs`, ввод забирает экран, мир стоит):
//!
//! * **Концовка** ([`Screen::End`], `CEndGameWnd`, `endgamewnd.in2`): картина `end_*.bmp` во весь экран, рамка
//!   `end_transparent`, заголовок «Победа!»/«Поражение!»/«Отставка!» и текст картины (`endgamewnd.txt`), кнопка
//!   «Далее...» → счёт. Открывается сама, когда ядро закончило партию (`SimWorld::game_over`): все провинции,
//!   титул императора, признание чужого императора, потеря последней провинции; малая победа — принятие
//!   диалога Q8; отставка — Esc-меню → подтверждение `confirmation;msg_retire`.
//! * **Счёт игры** ([`Screen::Score`], `CScoreWnd` по мотивам `stats.in2`): фон `stats/background.bmp`, круглые
//!   кнопки категорий (`scorewnd;btn_0…5`, «Всего» `btn_big_pic`) с очками exe, справа список строк раздела
//!   (`scorewnd;mil_*`, `econ_*`, …), «Всего» — десятки лучших держав по армии, экономике, дипломатии и
//!   престижу. «Выход» — главное меню.
//! * **Сохранить игру / Сохраненные игры** ([`Screen::Save`], [`Screen::LoadDlg`]; `save_dlg.in2`,
//!   `load_dlg.in2`): список слотов (дата, название), поле названия (до 60 знаков), «Сохранить» (в выбранный
//!   слот — с подтверждением перезаписи), «удалить», «закрыть»; загрузка в партии — с подтверждением
//!   `msg_sure_load`. Окно подтверждения — `confirm_dlg.in2`.
//! * **Автосохранение**: переключатели окна «Настройки» (`autosave_none`, `autosave_int_1…3` = выкл./15/30/60
//!   **игровых** минут — exe хранит таймер `autosave` в самом сохранении), выбор живёт в `localStorage`
//!   `koh.prefs` отдельно от сохранений; слот `koh.save.auto` переписывается.
//! * Отладка: **Shift+Z** — все провинции игроку (военная победа), **Shift+A** — автосохранение сейчас (если
//!   оно включено в настройках).
//! * Задания планировщика событий (Q20) — в счётчики «Держава»: принятые и выполненные (`stat_quest`).

use std::collections::HashMap;

use bevy::asset::LoadState;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use serde::{Deserialize, Serialize};

use super::advantages::MinorVictory;
use super::assets::RawBytes;
use super::campaign::{Campaign, Request, Requests, SaveEntry, storage, toast};
use super::events::EventEngineRes;
use super::front::{Front, FrontInput, PrefRadio, Screen, Z_FRONT, nearest, screen_sprite};
use super::load::GameData;
use super::sim::{SimTablesRes, SimWorldRes};
use super::sound::{MusicOverride, SoundCue, SoundRequests};
use super::text::{Align, BitmapText, Fonts};
use super::ui::OpenWindows;
use crate::data::screens::{IRect, WindowLayout};
use crate::sim::endgame::{
    AUTOSAVE_MINUTES, EndKind, EndTitle, Ending, GameStats, ScoreCard, ScoreCat,
};
use crate::sim::events::{Outcome, Phase};
use crate::sim::tables::Profession;
use crate::view::sound::{MusicState, end_herald, end_music as end_track};
use crate::view::virtual_to_world;

/// Ключ настроек в хранилище (отдельно от сохранений).
pub const PREFS_KEY: &str = "koh.prefs";
/// Автосохранение по умолчанию — выкл. (как стоял переключатель окна настроек до Q22; умолчание оригинала
/// не установлено).
pub const AUTOSAVE_DEFAULT_MINUTES: u32 = 0;
/// Места в рейтингах печатаются с 1 (exe печатает индекс с 0 — первое место «0»).
pub const POSITION_ONE_BASED: bool = true;
/// Строк в «десятке» раздела «Всего» (exe `FUN_00518ab0`: 10).
const TOP_N: usize = 10;
/// Длина названия сохранения (`save_dlg.in2` `maxchars = 60`).
const NAME_MAX: usize = 60;
/// Шаг строк списка сохранений (`selected_row.bmp` 392×21).
const ROW_H: i32 = 21;

const Z_END: f32 = Z_FRONT + 5.0;
const GOLD: Color = Color::srgb(217.0 / 255.0, 189.0 / 255.0, 131.0 / 255.0);
const PALE: Color = Color::srgb(245.0 / 255.0, 227.0 / 255.0, 168.0 / 255.0);
const SCORE_TEXT: Color = Color::srgb(0.93, 0.88, 0.74);
const SCORE_HEAD: Color = Color::srgb(0.98, 0.84, 0.45);

/// Экраны этого модуля (ввод и сборка — здесь, а не в `front::menu_input`).
pub fn own_screen(s: Screen) -> bool {
    matches!(
        s,
        Screen::End | Screen::Score | Screen::Save | Screen::LoadDlg | Screen::Retire
    )
}

// ---------------------------------------------------------------------------------------------
// настройки автосохранения
// ---------------------------------------------------------------------------------------------

/// Интервал автосохранения в игровых минутах (0 — выкл.); хранится в `koh.prefs`.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosavePrefs {
    #[serde(default)]
    pub minutes: u32,
}

impl Default for AutosavePrefs {
    fn default() -> Self {
        storage::get_raw(PREFS_KEY)
            .and_then(|s| serde_json::from_str::<AutosavePrefs>(&s).ok())
            .filter(|p| AUTOSAVE_MINUTES.contains(&p.minutes))
            .unwrap_or(AutosavePrefs {
                minutes: AUTOSAVE_DEFAULT_MINUTES,
            })
    }
}

impl AutosavePrefs {
    /// Переключатель окна настроек (`prefs.in2`) → минуты.
    pub fn radio_minutes(name: &str) -> Option<u32> {
        let i = match name {
            "autosave_none" => 0,
            "autosave_int_1" => 1,
            "autosave_int_2" => 2,
            "autosave_int_3" => 3,
            _ => return None,
        };
        Some(AUTOSAVE_MINUTES[i])
    }

    pub fn set(&mut self, minutes: u32) {
        self.minutes = minutes;
        info!(
            "автосохранение: {}",
            if minutes == 0 {
                "выкл.".into()
            } else {
                format!("каждые {minutes} игровых мин.")
            }
        );
        if let Ok(s) = serde_json::to_string(self)
            && let Err(e) = storage::set_raw(PREFS_KEY, &s)
        {
            warn!("настройки не сохранены: {e}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// ресурсы
// ---------------------------------------------------------------------------------------------

/// Строки (`data/endgame.json`) и раскладки окон.
#[derive(Resource)]
pub struct EndData {
    strings: HashMap<String, String>,
    save: WindowLayout,
    load: WindowLayout,
    confirm: WindowLayout,
}

impl EndData {
    fn s(&self, key: &str) -> String {
        self.strings
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    /// Строка с `%d`/`%s` по порядку.
    fn fmt(&self, key: &str, args: &[String]) -> String {
        let mut out = String::new();
        let mut rest = self.s(key);
        let mut it = args.iter();
        while let Some(i) = rest.find('%') {
            out.push_str(&rest[..i]);
            let spec = rest[i + 1..].chars().next();
            match spec {
                Some('d' | 's') => {
                    out.push_str(it.next().map_or("", String::as_str));
                    rest = rest[i + 2..].to_owned();
                }
                _ => {
                    out.push('%');
                    rest = rest[i + 1..].to_owned();
                }
            }
        }
        out.push_str(&rest);
        out
    }
}

#[derive(Resource)]
struct EndPending(Vec<Handle<RawBytes>>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Confirm {
    Retire,
    Overwrite,
    Delete,
    Load,
}

/// Состояние экранов: показанная концовка, счёт, окно сохранений.
#[derive(Resource, Debug)]
pub struct EndUi {
    shown: Option<Ending>,
    card: Option<ScoreCard>,
    /// Снимок статистики на момент концовки (счёт не меняется, пока открыт).
    stats: GameStats,
    cat: ScoreCat,
    name: String,
    selected: Option<String>,
    list: Vec<SaveEntry>,
    scroll: usize,
    confirm: Option<Confirm>,
    /// Пересобрать экран.
    rev: u32,
}

impl Default for EndUi {
    fn default() -> Self {
        Self {
            shown: None,
            card: None,
            stats: GameStats::default(),
            cat: ScoreCat::Total,
            name: String::new(),
            selected: None,
            list: Vec::new(),
            scroll: 0,
            confirm: None,
            rev: 0,
        }
    }
}

impl EndUi {
    fn refresh_list(&mut self) {
        self.list = storage::list();
        self.list.reverse();
        if self
            .selected
            .as_ref()
            .is_some_and(|s| !self.list.iter().any(|e| &e.slot == s))
        {
            self.selected = None;
        }
        self.scroll = self.scroll.min(self.list.len().saturating_sub(1));
        self.rev += 1;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Continue,
    Cat(ScoreCat),
    ScoreExit,
    Row(usize),
    Ok,
    Delete,
    Close,
    Yes,
    No,
}

/// Щелчковые зоны собранного экрана (экранные px).
#[derive(Resource, Default)]
struct Hits(Vec<(IRect, Hit)>);

#[derive(Component)]
struct EndRoot;

pub struct EndgamePlugin;

impl Plugin for EndgamePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AutosavePrefs>()
            .init_resource::<EndUi>()
            .init_resource::<Hits>()
            .add_systems(Startup, start_loading)
            .add_systems(
                Update,
                (
                    finish_loading,
                    watch_ending,
                    count_quests,
                    debug_keys,
                    autosave_tick,
                    dialog_pause,
                    end_input,
                    build_end_screens,
                    sync_autosave_radios,
                    end_music,
                )
                    .chain()
                    .after(super::campaign::apply_requests),
            );
    }
}

fn start_loading(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(EndPending(vec![
        assets.load("data/endgame.json"),
        assets.load("ui/endgame/save_dlg.in2"),
        assets.load("ui/endgame/load_dlg.in2"),
        assets.load("ui/endgame/confirm_dlg.in2"),
    ]));
}

fn finish_loading(
    mut commands: Commands,
    pending: Option<Res<EndPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
) {
    let Some(p) = pending else { return };
    if p.0
        .iter()
        .any(|h| matches!(assets.get_load_state(h), Some(LoadState::Failed(_))))
    {
        error!("концовки: данные не загрузились");
        commands.remove_resource::<EndPending>();
        return;
    }
    let Some(b) = p.0.iter().map(|h| raw.get(h)).collect::<Option<Vec<_>>>() else {
        return;
    };
    commands.remove_resource::<EndPending>();
    #[derive(Deserialize)]
    struct Doc {
        strings: HashMap<String, String>,
    }
    let doc: Option<Doc> = serde_json::from_slice(&b[0].0).ok();
    let (Some(doc), Some(save), Some(load), Some(confirm)) = (
        doc,
        WindowLayout::from_bytes(&b[1].0),
        WindowLayout::from_bytes(&b[2].0),
        WindowLayout::from_bytes(&b[3].0),
    ) else {
        error!("концовки: данные не разобрались");
        return;
    };
    info!(
        "концовки: {} строк, окна сохранения и подтверждения",
        doc.strings.len()
    );
    commands.insert_resource(EndData {
        strings: doc.strings,
        save,
        load,
        confirm,
    });
}

// ---------------------------------------------------------------------------------------------
// логика
// ---------------------------------------------------------------------------------------------

fn ending_ru(kind: EndKind) -> &'static str {
    match kind {
        EndKind::MilitaryVictory => "военная победа",
        EndKind::Emperor => "император Европы",
        EndKind::Minor => "малая победа",
        EndKind::MilitaryDefeat => "военное поражение",
        EndKind::OtherEmperor => "признан чужой император",
        EndKind::Retirement => "отставка",
    }
}

/// Ядро закончило партию → картина концовки; принятая малая победа (Q8) → концовка.
#[allow(clippy::too_many_arguments)]
fn watch_ending(
    world: Option<ResMut<SimWorldRes>>,
    tables: Option<Res<SimTablesRes>>,
    mut victory: ResMut<MinorVictory>,
    mut ui: ResMut<EndUi>,
    mut front: ResMut<Front>,
    mut open: ResMut<OpenWindows>,
    campaign: Res<Campaign>,
) {
    let (Some(mut world), Some(tables)) = (world, tables) else {
        return;
    };
    if victory.accepted {
        victory.accepted = false;
        if world.game_over().is_none() && campaign.started {
            world.0.end_game(EndKind::Minor);
        }
    }
    let over = world.game_over();
    if over.is_none() {
        ui.shown = None;
        return;
    }
    if over == ui.shown || !campaign.started {
        return;
    }
    let e = over.expect("проверено выше");
    let card = world.score_card(&tables);
    let secs = e.at_ms / 1000;
    info!(
        "концовка: {} ({:?}), такт {}, игровое время {}:{:02}:{:02}",
        ending_ru(e.kind),
        e.kind,
        e.ticks,
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    );
    info!(
        "счёт: армия {}, экономика {}, дипломатия {}, шпионаж {}, держава {} (вера {}), знать {}, всего {}",
        card.military,
        card.economy,
        card.diplomacy,
        card.espionage,
        card.kingdom + card.religion,
        card.religion,
        card.knights,
        card.total
    );
    // мир встаёт (ядро часы не трогает)
    world.clock.paused = true;
    ui.shown = Some(e);
    ui.card = Some(card);
    ui.stats = world.endgame.stats.clone();
    ui.cat = ScoreCat::Total;
    ui.confirm = None;
    ui.rev += 1;
    open.0.clear();
    front.open(Screen::End);
}

/// Музыка экранов концовок (Q24 [`MusicOverride`]): картина — трек по заголовку (победа / поражение /
/// отставка), «Счёт игры» — свой; окна сохранения и уход с экранов — снова музыка по экрану и бою.
/// Открытие картины вестник объявляет репликой концовки ([`SoundRequests`]).
fn end_music(
    front: Res<Front>,
    ui: Res<EndUi>,
    music: Option<ResMut<MusicOverride>>,
    requests: Option<ResMut<SoundRequests>>,
    mut announced: Local<Option<Ending>>,
) {
    let (Some(mut music), Some(mut requests)) = (music, requests) else {
        return;
    };
    let screen = front.screen();
    let want = match screen {
        Some(Screen::End) => ui.shown.map(|e| end_track(e.kind.title())),
        Some(Screen::Score) => Some(MusicState::Score),
        _ => None,
    };
    if music.0 != want {
        music.0 = want;
    }
    if screen == Some(Screen::End) && ui.shown.is_some() && ui.shown != *announced {
        *announced = ui.shown;
        if let Some(h) = ui.shown.and_then(|e| end_herald(e.kind)) {
            requests.0.push(SoundCue::Herald(h.into()));
        }
    }
}

/// Задания планировщика событий (Q20): принятые (идут) и выполненные — в счётчики ядра.
fn count_quests(world: Option<ResMut<SimWorldRes>>, events: Option<Res<EventEngineRes>>) {
    let (Some(mut world), Some(events)) = (world, events) else {
        return;
    };
    let Some(p) = world.player else { return };
    if world.game_over().is_some() {
        return;
    }
    let eg = &world.endgame;
    let news: Vec<(u32, bool)> = events
        .engine
        .active
        .iter()
        .filter(|a| a.kingdom == p)
        .filter_map(|a| match a.phase {
            Phase::Running if !eg.quests_seen.contains(&a.id) => Some((a.id, false)),
            Phase::Notice(Outcome::Success)
                if eg.quests_seen.contains(&a.id) && !eg.quests_won.contains(&a.id) =>
            {
                Some((a.id, true))
            }
            _ => None,
        })
        .collect();
    if news.is_empty() {
        return;
    }
    let w = world.bypass_change_detection();
    for (id, ok) in news {
        w.stat_quest(id, ok);
    }
}

/// Shift+Z — все провинции игроку (военная победа), Shift+A — автосохранение сейчас.
#[allow(clippy::too_many_arguments)]
fn debug_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    world: Option<ResMut<SimWorldRes>>,
    tables: Option<Res<SimTablesRes>>,
    prefs: Res<AutosavePrefs>,
    front: Res<Front>,
    campaign: Res<Campaign>,
    mut requests: ResMut<Requests>,
) {
    if front.visible() || !campaign.started {
        return;
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if !shift {
        return;
    }
    if keys.just_pressed(KeyCode::KeyA) {
        if prefs.minutes == 0 {
            info!("отладка: Shift+A — автосохранение выключено в настройках");
            toast(&mut commands, "Автосохранение выключено (Настройки)".into());
        } else {
            info!("отладка: Shift+A — автосохранение сейчас");
            requests.0.push(Request::Autosave);
        }
    }
    if keys.just_pressed(KeyCode::KeyZ) {
        let (Some(mut world), Some(tables)) = (world, tables) else {
            return;
        };
        let Some(p) = world.player else { return };
        if world.game_over().is_some() {
            return;
        }
        let ids: Vec<_> = world
            .provinces
            .iter()
            .filter(|pr| pr.owner != Some(p))
            .map(|pr| pr.id)
            .collect();
        let mut taken = 0;
        for id in ids {
            if world.0.conquer(&tables, id, p).is_ok() {
                taken += 1;
            }
        }
        info!("отладка: Shift+Z — игроку отдано провинций: {taken}");
        if let Some(k) = world.ending_check() {
            world.0.end_game(k);
        }
    }
}

/// Пора — автосохранение (игровое время; окно настроек; на экранах вне партии — нет).
fn autosave_tick(
    world: Option<Res<SimWorldRes>>,
    prefs: Res<AutosavePrefs>,
    front: Res<Front>,
    campaign: Res<Campaign>,
    mut requests: ResMut<Requests>,
) {
    let Some(world) = world else { return };
    if front.visible() || !campaign.started || world.player.is_none() {
        return;
    }
    if world.autosave_due(prefs.minutes)
        && !requests.0.iter().any(|r| matches!(r, Request::Autosave))
    {
        info!("автосохранение по таймеру: {} игровых мин.", prefs.minutes);
        requests.0.push(Request::Autosave);
    }
}

/// Окна сохранения и подтверждения отставки останавливают мир; закрыли — как было.
fn dialog_pause(
    world: Option<ResMut<SimWorldRes>>,
    front: Res<Front>,
    campaign: Res<Campaign>,
    mut held: Local<Option<(bool, u32)>>,
) {
    let Some(mut world) = world else { return };
    let dialog = matches!(
        front.screen(),
        Some(Screen::Save | Screen::LoadDlg | Screen::Retire)
    );
    match (*held, dialog) {
        (None, true) => {
            *held = Some((world.clock.paused, campaign.generation));
            if !world.clock.paused {
                world.clock.paused = true;
            }
        }
        (Some((was, generation)), false) => {
            *held = None;
            // после загрузки и концовки паузой правит своё
            if !front.visible() && world.game_over().is_none() && generation == campaign.generation
            {
                world.clock.paused = was;
            }
        }
        _ => {}
    }
}

/// Ввод экранов: щелчки по зонам, клавиши, набор названия.
#[allow(clippy::too_many_arguments)]
fn end_input(
    input: Res<FrontInput>,
    mut chars: MessageReader<KeyboardInput>,
    mut front: ResMut<Front>,
    mut ui: ResMut<EndUi>,
    hits: Res<Hits>,
    mut requests: ResMut<Requests>,
    world: Option<ResMut<SimWorldRes>>,
    data: Option<Res<GameData>>,
    mut last_screen: Local<Option<Screen>>,
) {
    let screen = front.screen();
    let typed: Vec<KeyboardInput> = chars.read().cloned().collect();
    // вход в окно сохранений: свежий список и название по умолчанию
    if screen != *last_screen {
        *last_screen = screen;
        if matches!(screen, Some(Screen::Save | Screen::LoadDlg)) {
            ui.selected = None;
            ui.confirm = None;
            ui.scroll = 0;
            ui.name = match (&world, &data) {
                (Some(w), Some(d)) if screen == Some(Screen::Save) => {
                    super::campaign::save_name(d, &w.0)
                }
                _ => String::new(),
            };
            ui.refresh_list();
        }
        if screen == Some(Screen::Retire) {
            ui.confirm = Some(Confirm::Retire);
            ui.rev += 1;
        }
    }
    let Some(screen) = screen.filter(|s| own_screen(*s)) else {
        return;
    };
    let hit = if input.click {
        hits.0
            .iter()
            .rev()
            .find(|(r, _)| input.over(*r))
            .map(|(_, h)| *h)
    } else {
        None
    };
    let esc = input.keys.contains(&KeyCode::Escape);
    let enter = input.keys.contains(&KeyCode::Enter) || input.keys.contains(&KeyCode::NumpadEnter);

    // подтверждение поверх окна
    if let Some(c) = ui.confirm {
        let answer = match hit {
            Some(Hit::Yes) => Some(true),
            Some(Hit::No) => Some(false),
            _ if esc => Some(false),
            _ if enter => Some(true),
            _ => None,
        };
        let Some(yes) = answer else { return };
        ui.confirm = None;
        ui.rev += 1;
        match (c, yes) {
            (Confirm::Retire, true) => {
                if let Some(mut w) = world {
                    info!("отставка: игрок сложил корону");
                    w.0.end_game(EndKind::Retirement);
                }
            }
            (Confirm::Retire, false) => front.close(),
            (Confirm::Overwrite, true) => save_now(&mut ui, &mut front, &mut requests, true),
            (Confirm::Delete, true) => {
                if let Some(slot) = ui.selected.take() {
                    match storage::delete(&slot) {
                        Ok(()) => info!("сохранение удалено: {slot}"),
                        Err(e) => error!("удаление {slot}: {e}"),
                    }
                    ui.refresh_list();
                }
            }
            (Confirm::Load, true) => {
                if let Some(slot) = ui.selected.clone() {
                    requests.0.push(Request::Load(slot));
                }
            }
            _ => {}
        }
        return;
    }

    match screen {
        Screen::End => {
            if hit == Some(Hit::Continue) || enter || esc || input.keys.contains(&KeyCode::Space) {
                info!("концовка: «Далее...» — счёт партии");
                front.open(Screen::Score);
            }
        }
        Screen::Score => match hit {
            Some(Hit::Cat(c)) if c != ui.cat => {
                info!("счёт: раздел {c:?}");
                ui.cat = c;
                ui.rev += 1;
            }
            Some(Hit::ScoreExit) => {
                info!("счёт: выход в главное меню");
                requests.0.push(Request::ToMenu);
            }
            _ if esc => requests.0.push(Request::ToMenu),
            _ => {}
        },
        Screen::Save | Screen::LoadDlg => {
            let saving = screen == Screen::Save;
            if saving {
                let mut changed = false;
                for k in &typed {
                    if k.state != ButtonState::Pressed {
                        continue;
                    }
                    match &k.logical_key {
                        Key::Backspace => changed |= ui.name.pop().is_some(),
                        Key::Character(s) => {
                            for ch in s.chars().filter(|c| !c.is_control()) {
                                if ui.name.chars().count() < NAME_MAX {
                                    ui.name.push(ch);
                                    changed = true;
                                }
                            }
                        }
                        Key::Space if ui.name.chars().count() < NAME_MAX => {
                            ui.name.push(' ');
                            changed = true;
                        }
                        _ => {}
                    }
                }
                if changed {
                    ui.rev += 1;
                }
            }
            if input.wheel != 0.0 && !ui.list.is_empty() {
                let max = ui.list.len().saturating_sub(1);
                ui.scroll = if input.wheel > 0.0 {
                    ui.scroll.saturating_sub(1)
                } else {
                    (ui.scroll + 1).min(max)
                };
                ui.rev += 1;
            }
            match hit {
                Some(Hit::Row(i)) => {
                    if let Some(e) = ui.list.get(i).cloned() {
                        ui.selected = Some(e.slot.clone());
                        if saving {
                            ui.name = e.meta.name.clone();
                        }
                        ui.rev += 1;
                    }
                }
                Some(Hit::Ok) => {
                    if saving {
                        save_now(&mut ui, &mut front, &mut requests, false);
                    } else if ui.selected.is_some() {
                        ui.confirm = Some(Confirm::Load);
                        ui.rev += 1;
                    }
                }
                Some(Hit::Delete) if ui.selected.is_some() => {
                    ui.confirm = Some(Confirm::Delete);
                    ui.rev += 1;
                }
                Some(Hit::Close) => front.close(),
                _ if esc => front.close(),
                _ if enter && saving => save_now(&mut ui, &mut front, &mut requests, false),
                _ => {}
            }
        }
        _ => {}
    }
}

/// «Сохранить»: в выбранный слот — после подтверждения перезаписи.
fn save_now(ui: &mut EndUi, front: &mut Front, requests: &mut Requests, confirmed: bool) {
    let name = ui.name.trim().to_owned();
    if name.is_empty() {
        return;
    }
    if ui.selected.is_some() && !confirmed {
        ui.confirm = Some(Confirm::Overwrite);
        ui.rev += 1;
        return;
    }
    requests.0.push(Request::SaveAs {
        name,
        slot: ui.selected.clone(),
    });
    front.close();
}

/// Кружки автосохранения в окне настроек.
fn sync_autosave_radios(prefs: Res<AutosavePrefs>, mut q: Query<(&PrefRadio, &mut Sprite)>) {
    for (r, mut sprite) in &mut q {
        let Some(m) = AutosavePrefs::radio_minutes(&r.0) else {
            continue;
        };
        let frame = if m == prefs.minutes { 1.0 } else { 0.0 };
        let want = Some(Rect::new(0.0, frame * 16.0, 17.0, frame * 16.0 + 16.0));
        if sprite.rect != want {
            sprite.rect = want;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// сборка экранов
// ---------------------------------------------------------------------------------------------

struct Ctx<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    root: Entity,
    assets: &'a AssetServer,
    hits: &'a mut Vec<(IRect, Hit)>,
}

impl Ctx<'_, '_, '_> {
    fn img(&self, name: &str) -> Handle<Image> {
        nearest(self.assets, &format!("ui/endgame/{name}.png"))
    }

    fn sprite(&mut self, name: &str, rect: Option<Rect>, at: Vec2, z: f32) {
        let image = self.img(name);
        self.commands
            .spawn((ChildOf(self.root), screen_sprite(image, rect, at, z)));
    }

    fn shade(&mut self, alpha: f32, z: f32) {
        self.commands.spawn((
            ChildOf(self.root),
            Sprite::from_color(Color::srgba(0.0, 0.0, 0.0, alpha), Vec2::new(1024.0, 768.0)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(0.0, 0.0, z),
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        shadow: Option<Color>,
        x: f32,
        y: f32,
        w: f32,
        align: Align,
        z: f32,
    ) {
        let mut t = BitmapText::new(s, font).color(color).align(align).width(w);
        if let Some(c) = shadow {
            t = t.shadow(c);
        }
        self.commands
            .spawn((ChildOf(self.root), t, Transform::from_xyz(x, -y, z)));
    }

    fn hit(&mut self, r: IRect, h: Hit) {
        self.hits.push((r, h));
    }
}

fn rgba(c: Option<[u8; 4]>, or: Color) -> Color {
    c.map_or(or, |[r, g, b, a]| Color::srgba_u8(r, g, b, a))
}

/// Пересобирает экран этого модуля при смене экрана или состояния.
#[allow(clippy::too_many_arguments)]
fn build_end_screens(
    mut commands: Commands,
    front: Res<Front>,
    ui: Res<EndUi>,
    end: Option<Res<EndData>>,
    data: Option<Res<GameData>>,
    fonts: Option<Res<Fonts>>,
    world: Option<Res<SimWorldRes>>,
    assets: Res<AssetServer>,
    roots: Query<Entity, With<EndRoot>>,
    mut hits: ResMut<Hits>,
    mut shown: Local<Option<(Option<Screen>, u32)>>,
) {
    let (Some(end), Some(data), Some(fonts)) = (end, data, fonts) else {
        return;
    };
    let screen = front.screen().filter(|s| own_screen(*s));
    let key = (screen, ui.rev);
    if *shown == Some(key) {
        return;
    }
    *shown = Some(key);
    for e in &roots {
        commands.entity(e).despawn();
    }
    hits.0.clear();
    let Some(screen) = screen else { return };
    let root = commands
        .spawn((
            EndRoot,
            Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z_END)),
            Visibility::Inherited,
        ))
        .id();
    let mut cx = Ctx {
        commands: &mut commands,
        root,
        assets: &assets,
        hits: &mut hits.0,
    };
    match screen {
        Screen::End => build_end(&mut cx, &end, &fonts, &ui),
        Screen::Score => build_score(&mut cx, &end, &data, world.as_deref(), &ui),
        Screen::Save | Screen::LoadDlg => build_dialog(&mut cx, &end, &ui, screen == Screen::Save),
        Screen::Retire => cx.shade(0.45, 0.0),
        _ => {}
    }
    if let Some(c) = ui.confirm {
        build_confirm(&mut cx, &end, c);
    }
}

/// Картина концовки: `endgamewnd.in2` — заголовок 364,78,300,36, текст 0,128,1024,512 по центру, «Далее...»
/// 465,662,100,21.
fn build_end(cx: &mut Ctx, end: &EndData, fonts: &Fonts, ui: &EndUi) {
    let Some(e) = ui.shown else { return };
    cx.commands.spawn((
        ChildOf(cx.root),
        Sprite::from_color(Color::BLACK, Vec2::new(1024.0, 768.0)),
        Anchor::TOP_LEFT,
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));
    cx.sprite(e.kind.picture(), None, Vec2::ZERO, 0.1);
    cx.sprite("end_frame", None, Vec2::ZERO, 0.2);
    let title = match e.kind.title() {
        EndTitle::Victory => "endgamewnd;victory",
        EndTitle::Defeat => "endgamewnd;defeat",
        EndTitle::Retire => "endgamewnd;retire",
    };
    cx.text(
        end.s(title),
        "old_eng_22",
        GOLD,
        Some(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        364.0,
        84.0,
        300.0,
        Align::Center,
        0.5,
    );
    let body = end.s(&format!("endgamewnd;{}.bmp", e.kind.picture()));
    // вертикально по центру поля 128…640 (BL_CENTERVALIGN)
    let font = "old_eng_22";
    let lines = fonts
        .get(font)
        .map_or(1, |f| f.font.wrap(&body, 1000.0).len()) as f32;
    let h = lines * fonts.height(font);
    let y = 128.0 + ((512.0 - h) / 2.0).max(0.0);
    cx.text(
        body,
        font,
        Color::WHITE,
        Some(Color::srgba(0.0, 0.0, 0.0, 0.8)),
        12.0,
        y,
        1000.0,
        Align::Center,
        0.5,
    );
    cx.sprite("cont_button", None, Vec2::new(465.0, 662.0), 0.4);
    cx.text(
        end.s("endgamewnd;btn_continue"),
        "mon_cor_14",
        GOLD,
        None,
        465.0,
        664.0,
        100.0,
        Align::Center,
        0.5,
    );
    cx.hit(IRect::new(465, 662, 100, 21), Hit::Continue);
}

/// Кнопки категорий на фоне `stats/background.bmp` (`stats.in2`: 85×85 у x = 102 / 844, y = 187 + 110·i):
/// (категория, кадр-строка `score_buttons.png`, левая колонка, ряд).
const SCORE_BUTTONS: [(ScoreCat, usize, bool, usize); 7] = [
    (ScoreCat::Military, 3, true, 0),
    (ScoreCat::Economy, 4, true, 1),
    (ScoreCat::Diplomacy, 0, true, 2),
    (ScoreCat::Espionage, 6, true, 3),
    (ScoreCat::Kingdom, 1, false, 0),
    (ScoreCat::Knights, 7, false, 1),
    (ScoreCat::Total, 2, false, 2),
];

fn cat_label_key(c: ScoreCat) -> &'static str {
    match c {
        ScoreCat::Military => "scorewnd;btn_0",
        ScoreCat::Economy => "scorewnd;btn_1",
        ScoreCat::Diplomacy => "scorewnd;btn_2",
        ScoreCat::Espionage => "scorewnd;btn_3",
        ScoreCat::Kingdom => "scorewnd;btn_4",
        ScoreCat::Knights => "scorewnd;btn_5",
        ScoreCat::Total => "scorewnd;btn_big_pic",
    }
}

fn place(rank: &[usize], k: Option<usize>) -> String {
    k.and_then(|k| ScoreCard::place(rank, k))
        .map_or("—".into(), |p| {
            if POSITION_ONE_BASED { p } else { p - 1 }.to_string()
        })
}

/// Мн. ч. профессий для `nob_hired`/`nob_lost` («%s нанято»).
fn profession_plural(p: Profession) -> &'static str {
    match p {
        Profession::Marshal => "Полководцев",
        Profession::Merchant => "Торговцев",
        Profession::Cleric => "Миссионеров",
        Profession::Landlord => "Мажордомов",
        Profession::Builder => "Зодчих",
        Profession::Spy => "Шпионов",
    }
}

/// Строки раздела (порядок exe `FUN_005174f0`…`FUN_00518610`).
fn score_lines(
    end: &EndData,
    c: ScoreCat,
    s: &GameStats,
    card: &ScoreCard,
    player: Option<usize>,
) -> (String, Vec<String>) {
    let n = |v: i64| v.to_string();
    let f =
        |key: &str, a: &[i64]| end.fmt(key, &a.iter().map(|v| v.to_string()).collect::<Vec<_>>());
    let probes = s.probes.max(1);
    match c {
        ScoreCat::Military => (
            end.s("scorewnd;mil_title"),
            vec![
                f("scorewnd;mil_battles", &[s.battles]),
                f("scorewnd;mil_turned", &[s.battles_turned]),
                f("scorewnd;mil_close", &[s.battles_close]),
                f("scorewnd;mil_won", &[s.battles_won]),
                f("scorewnd;mil_conquest", &[s.battles_conquest]),
                f("scorewnd;mil_cities_lost", &[s.battles_cities_lost]),
                f("scorewnd;mil_plunder", &[s.battles_plunder]),
                end.fmt("scorewnd;mil_position", &[place(&card.rank_mil, player)]),
            ],
        ),
        ScoreCat::Economy => (
            end.s("scorewnd;econ_title"),
            vec![
                f("scorewnd;econ_gold_earn", &[s.gold_earned]),
                f("scorewnd;econ_gold_spent", &[s.gold_spent]),
                f("scorewnd;econ_piety_earn", &[s.piety_earned]),
                f("scorewnd;econ_piety_spent", &[s.piety_spent]),
                f("scorewnd;econ_books_earn", &[s.books_earned]),
                f("scorewnd;econ_books_spent", &[s.books_spent]),
                f("scorewnd;econ_buildings", &[s.buildings]),
                f("scorewnd;econ_vassal_income", &[s.vassal_income]),
                f("scorewnd;econ_vassal_expenses", &[s.vassal_expenses]),
                end.fmt("scorewnd;econ_position", &[place(&card.rank_econ, player)]),
            ],
        ),
        ScoreCat::Diplomacy => (
            end.s("scorewnd;dipl_title"),
            vec![
                f("scorewnd;dipl_props", &[s.props, s.props_accepted]),
                f(
                    "scorewnd;dipl_props_rcvd",
                    &[s.props_rcvd, s.props_rcvd_accepted],
                ),
                f("scorewnd;dipl_wars", &[s.wars]),
                f("scorewnd;dipl_peaces", &[s.peaces]),
                f("scorewnd;dipl_trades", &[s.trades, s.break_trades]),
                f("scorewnd;dipl_pacts", &[s.pacts, s.break_pacts]),
                f("scorewnd;dipl_dishonor_alliances", &[s.dishonor_alliance]),
                f("scorewnd;dipl_vassals", &[s.vassals_got, s.vassals_lost]),
                f("scorewnd;dipl_vassal", &[s.became_vassal, s.ceased_vassal]),
                f("scorewnd;dipl_marriages", &[s.marriages]),
                f("scorewnd;dipl_relation", &[s.relation_sum / probes]),
                end.fmt("scorewnd;dipl_position", &[place(&card.rank_dipl, player)]),
            ],
        ),
        ScoreCat::Espionage => (
            end.s("scorewnd;spy_title"),
            vec![
                f(
                    "scorewnd;spy_infiltrated",
                    &[s.spy_infiltrated, s.spy_succ_infiltrated],
                ),
                f(
                    "scorewnd;spied_infiltrated",
                    &[s.spied_infiltrated, s.spied_succ_infiltrated],
                ),
                f("scorewnd;spy_gold", &[s.spy_gold, s.spy_success_gold]),
                f("scorewnd;spy_actions", &[s.spy_actions, s.spy_success]),
                f(
                    "scorewnd;spied_actions",
                    &[s.spied_actions, s.spied_success],
                ),
                f("scorewnd;spied_imprison", &[s.spied_imprison]),
                f("scorewnd;spy_imprison", &[s.spy_imprison]),
            ],
        ),
        ScoreCat::Kingdom => {
            let mut v = vec![
                f("scorewnd;kingdom_disorders", &[s.disorders]),
                f("scorewnd;kingdom_rebels", &[s.rebels]),
                f("scorewnd;kingdom_happiness", &[s.happiness_sum / probes]),
                f("scorewnd;kingdom_power", &[s.power_sum / probes]),
                f("scorewnd;kingdom_quests", &[s.quests]),
                f("scorewnd;kingdom_quests_success", &[s.quests_succeeded]),
                f("scorewnd;kingdom_imprison", &[s.imprison]),
                f("scorewnd;kingdom_imprisoned", &[s.imprisoned]),
                String::new(),
                end.s("scorewnd;rel_title"),
            ];
            v.extend([
                f("scorewnd;rel_realms", &[s.realms_converted]),
                f("scorewnd;rel_religion_changed", &[s.religion_changed]),
                f("scorewnd;rel_popes", &[s.popes]),
                f("scorewnd;rel_crusades", &[s.crusades]),
            ]);
            (end.s("scorewnd;kingdom_title"), v)
        }
        ScoreCat::Knights => {
            let mut v = Vec::new();
            for (i, p) in Profession::ALL.into_iter().enumerate() {
                v.push(end.fmt(
                    "scorewnd;nob_hired",
                    &[profession_plural(p).into(), n(s.nobles[i])],
                ));
            }
            for (i, p) in Profession::ALL.into_iter().enumerate() {
                v.push(end.fmt(
                    "scorewnd;nob_lost",
                    &[profession_plural(p).into(), n(s.nobles_lost[i])],
                ));
            }
            v.push(f("scorewnd;nob_kings_died", &[s.kings_died]));
            v.push(f("scorewnd;nob_family_died", &[s.princes_died]));
            v.push(f("scorewnd;nob_family_hired", &[s.family_hired]));
            (end.s("scorewnd;nob_title"), v)
        }
        ScoreCat::Total => (end.s("scorewnd;total_title"), Vec::new()),
    }
}

fn build_score(
    cx: &mut Ctx,
    end: &EndData,
    data: &GameData,
    world: Option<&SimWorldRes>,
    ui: &EndUi,
) {
    let Some(card) = &ui.card else { return };
    let player = world.and_then(|w| w.player);
    cx.sprite("score_back", None, Vec2::ZERO, 0.0);
    cx.text(
        end.s("scorewnd;wnd_title"),
        "old_eng_18",
        Color::srgb(0.12, 0.1, 0.06),
        Some(Color::srgba(1.0, 1.0, 1.0, 0.3)),
        312.0,
        12.0,
        400.0,
        Align::Center,
        0.5,
    );
    for (c, frame_row, left, row) in SCORE_BUTTONS {
        let x = if left { 102.0 } else { 844.0 };
        let y = 187.0 + 110.0 * row as f32;
        let sel = c == ui.cat;
        let f = if sel { 2.0 } else { 0.0 };
        let r = Rect::new(
            f * 85.0,
            frame_row as f32 * 85.0,
            f * 85.0 + 85.0,
            frame_row as f32 * 85.0 + 85.0,
        );
        cx.sprite("score_buttons", Some(r), Vec2::new(x, y), 0.3);
        cx.hit(IRect::new(x as i32, y as i32, 85, 85), Hit::Cat(c));
        // подпись «@@Армия@@%d»: название и очки рядом с кнопкой (у края экрана)
        let label = end.fmt(cat_label_key(c), &[card.get(c).to_string()]);
        let label = label.trim_matches('\n').to_owned();
        let (tx, align) = if left {
            (0.0, Align::Right)
        } else {
            (933.0, Align::Left)
        };
        let color = if sel { SCORE_HEAD } else { SCORE_TEXT };
        cx.text(
            label,
            "mon_cor_14",
            color,
            Some(Color::BLACK),
            tx,
            y + 26.0,
            98.0,
            align,
            0.5,
        );
    }
    // «Выход» — стрелка фона 861,687,126,53
    cx.text(
        end.s("scorewnd;btn_quit"),
        "mon_cor_18",
        SCORE_HEAD,
        Some(Color::BLACK),
        861.0,
        702.0,
        100.0,
        Align::Center,
        0.5,
    );
    cx.hit(IRect::new(861, 687, 126, 53), Hit::ScoreExit);
    // список 240,99,546,595
    let (lx, ly, lw) = (262.0, 112.0, 502.0);
    let kingdom_name = |k: usize| {
        world
            .map(|w| data.world.period(w.period))
            .and_then(|s| s.kingdoms.get(k))
            .map_or_else(|| format!("#{k}"), |kd| kd.name.ru.clone())
    };
    if let Some(e) = ui.shown {
        let secs = e.at_ms / 1000;
        let who = player.map(kingdom_name).unwrap_or_default();
        let line = format!(
            "{who}: {} · {}:{:02}:{:02} игрового времени",
            ending_ru(e.kind),
            secs / 3600,
            secs / 60 % 60,
            secs % 60
        );
        cx.text(
            line,
            "mon_cor_14",
            SCORE_TEXT,
            Some(Color::BLACK),
            lx,
            676.0,
            lw,
            Align::Center,
            0.5,
        );
    }
    let (title, lines) = score_lines(end, ui.cat, &ui.stats, card, player);
    cx.text(
        title,
        "old_eng_18",
        SCORE_HEAD,
        Some(Color::BLACK),
        lx,
        ly,
        lw,
        Align::Center,
        0.5,
    );
    if ui.cat != ScoreCat::Total {
        // подзаголовок внутри раздела («Статистика по религии» у «Державы»)
        let sub = end.s("scorewnd;rel_title");
        for (i, l) in lines.into_iter().enumerate() {
            let (font, color) = if l == sub {
                ("mon_cor_16", SCORE_HEAD)
            } else {
                ("mon_cor_14", SCORE_TEXT)
            };
            cx.text(
                l,
                font,
                color,
                Some(Color::BLACK),
                lx,
                ly + 40.0 + 24.0 * i as f32,
                lw,
                Align::Left,
                0.5,
            );
        }
        return;
    }
    // «Всего»: десятки лучших — армия, экономика / дипломатия, престиж
    let names = kingdom_name;
    let blocks = [
        ("scorewnd;total_mil", &card.rank_mil, 0.0, 0.0),
        ("scorewnd;total_econ", &card.rank_econ, 0.0, 1.0),
        ("scorewnd;total_dipl", &card.rank_dipl, 1.0, 0.0),
        ("scorewnd;total_total", &card.rank_total, 1.0, 1.0),
    ];
    for (key, rank, col, row) in blocks {
        let bx = lx + col * (lw / 2.0);
        let by = ly + 40.0 + row * 270.0;
        cx.text(
            end.s(key),
            "mon_cor_16",
            SCORE_HEAD,
            Some(Color::BLACK),
            bx,
            by,
            lw / 2.0 - 8.0,
            Align::Left,
            0.5,
        );
        for (i, &k) in rank.iter().take(TOP_N).enumerate() {
            let me = Some(k) == player;
            let color = if me { SCORE_HEAD } else { SCORE_TEXT };
            let mark = if me { " (вы)" } else { "" };
            cx.text(
                format!("{}. {}{mark}", i + 1, names(k)),
                "mon_cor_14",
                color,
                Some(Color::BLACK),
                bx + 6.0,
                by + 26.0 + 22.0 * i as f32,
                lw / 2.0 - 14.0,
                Align::Left,
                0.5,
            );
        }
        // своё место, если не в десятке
        if let Some(p) = player
            && let Some(pl) = ScoreCard::place(rank, p)
            && pl > TOP_N
        {
            cx.text(
                format!("{pl}. {} (вы)", names(p)),
                "mon_cor_14",
                SCORE_HEAD,
                Some(Color::BLACK),
                bx + 6.0,
                by + 26.0 + 22.0 * TOP_N as f32,
                lw / 2.0 - 14.0,
                Align::Left,
                0.5,
            );
        }
    }
}

/// «дд.мм.гг чч:мм» местного времени (дни → дата — алгоритм Хиннанта).
fn date_ru(secs: i64) -> String {
    if secs <= 0 {
        return "—".into();
    }
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{d:02}.{m:02}.{:02} {:02}:{:02}",
        y % 100,
        tod / 3600,
        tod / 60 % 60
    )
}

/// Окна «Сохранить игру» / «Сохраненные игры» по `save_dlg.in2` / `load_dlg.in2` (299,163 432×369).
fn build_dialog(cx: &mut Ctx, end: &EndData, ui: &EndUi, saving: bool) {
    let l = if saving { &end.save } else { &end.load };
    let (ox, oy) = (l.rect.x, l.rect.y);
    let o = Vec2::new(ox as f32, oy as f32);
    cx.shade(0.45, 0.0);
    cx.sprite(if saving { "save_back" } else { "load_back" }, None, o, 0.1);
    for c in &l.controls {
        let r = c.rect;
        let at = o + Vec2::new(r.x as f32, r.y as f32);
        match c.name.as_str() {
            "title" | "date" | "name" | "save" | "load" => {
                let Some(t) = &c.text else { continue };
                let color = rgba(c.text_color, PALE);
                let shadow = c.shadow_color.map(|_| rgba(c.shadow_color, Color::BLACK));
                let font = c.font.clone().unwrap_or("mon_cor_16".into());
                cx.text(
                    end.s(t),
                    &font,
                    color,
                    shadow,
                    at.x,
                    at.y + 3.0,
                    r.w as f32,
                    Align::Center,
                    0.5,
                );
                if matches!(c.name.as_str(), "save" | "load") {
                    cx.hit(r.offset(ox, oy), Hit::Ok);
                }
            }
            "delete" | "back" => {
                cx.sprite(
                    if c.name == "delete" {
                        "save_delete"
                    } else {
                        "save_close"
                    },
                    Some(Rect::new(0.0, 0.0, 35.0, 34.0)),
                    at,
                    0.3,
                );
                cx.hit(
                    r.offset(ox, oy),
                    if c.name == "delete" {
                        Hit::Delete
                    } else {
                        Hit::Close
                    },
                );
            }
            "game_list" => {
                let rows = (r.h / ROW_H).max(1) as usize;
                // фон списка в `back.rle` полупрозрачный — под ним карта; подложка
                cx.commands.spawn((
                    ChildOf(cx.root),
                    Sprite::from_color(
                        Color::srgba(0.05, 0.06, 0.08, 0.8),
                        Vec2::new(392.0, r.h as f32),
                    ),
                    Anchor::TOP_LEFT,
                    Transform::from_xyz(at.x, -at.y, 0.05),
                ));
                // `textcolor` списка (59,54,24) тёмный по тёмной подложке — строки светлые, выбранная — бледно-
                // золотая по подсветке `selected_row`
                if ui.list.is_empty() {
                    cx.text(
                        "Сохранений нет",
                        "mon_cor_14",
                        SCORE_TEXT,
                        None,
                        at.x,
                        at.y + 4.0,
                        r.w as f32 - 30.0,
                        Align::Center,
                        0.5,
                    );
                }
                for (i, e) in ui.list.iter().enumerate().skip(ui.scroll).take(rows) {
                    let y = at.y + ((i - ui.scroll) as i32 * ROW_H) as f32;
                    let sel = ui.selected.as_deref() == Some(e.slot.as_str());
                    if sel {
                        cx.sprite("save_row", None, Vec2::new(at.x, y), 0.2);
                    }
                    let color = if sel { PALE } else { SCORE_TEXT };
                    cx.text(
                        date_ru(e.saved_at),
                        "mon_cor_14",
                        color,
                        None,
                        at.x + 4.0,
                        y + 3.0,
                        104.0,
                        Align::Left,
                        0.5,
                    );
                    let name = if e.slot == storage::AUTOSAVE_SLOT {
                        format!("{} ·", e.meta.name)
                    } else {
                        e.meta.name.clone()
                    };
                    cx.text(
                        name,
                        "mon_cor_14",
                        color,
                        None,
                        at.x + 114.0,
                        y + 3.0,
                        270.0,
                        Align::Left,
                        0.5,
                    );
                    cx.hit(IRect::new(r.x + ox, y as i32, 392, ROW_H), Hit::Row(i));
                }
            }
            "child_2" if saving => {
                // поле названия: белый arial_10, курсор в конце
                let color = rgba(c.text_color, Color::WHITE);
                cx.text(
                    format!("{}_", ui.name),
                    "arial_10",
                    color,
                    None,
                    at.x + 2.0,
                    at.y + 2.0,
                    r.w as f32 - 4.0,
                    Align::Left,
                    0.5,
                );
            }
            _ => {}
        }
    }
}

/// Подтверждение (`confirm_dlg.in2`, по центру): заголовок, вопрос, «Да» / «Нет».
fn build_confirm(cx: &mut Ctx, end: &EndData, c: Confirm) {
    let l = &end.confirm;
    let (w, h) = (l.rect.w.max(1), l.rect.h.max(1));
    let (ox, oy) = ((1024 - w) / 2, (768 - h) / 2);
    let o = Vec2::new(ox as f32, oy as f32);
    cx.shade(0.35, 1.0);
    cx.sprite("confirm_back", None, o, 1.1);
    let msg = match c {
        Confirm::Retire => "confirmation;msg_retire",
        Confirm::Overwrite => "confirmation;msg_overwrite_save_game",
        Confirm::Delete => "confirmation;msg_delete_save_game",
        Confirm::Load => "confirmation;msg_sure_load",
    };
    for ctl in &l.controls {
        let r = ctl.rect;
        let at = o + Vec2::new(r.x as f32, r.y as f32);
        let font = ctl.font.clone().unwrap_or("mon_cor_14".into());
        let color = rgba(ctl.text_color, Color::BLACK);
        let shadow = ctl
            .shadow_color
            .map(|_| rgba(ctl.shadow_color, Color::BLACK));
        let text = match ctl.name.as_str() {
            "text" => end.s(msg),
            _ => ctl.text.as_deref().map(|t| end.s(t)).unwrap_or_default(),
        };
        let y = if ctl.name == "text" {
            at.y + 6.0
        } else {
            at.y + 5.0
        };
        cx.text(
            text,
            &font,
            color,
            shadow,
            at.x,
            y,
            r.w as f32,
            Align::Center,
            1.5,
        );
        match ctl.name.as_str() {
            "yes" => cx.hit(r.offset(ox, oy), Hit::Yes),
            "no" => cx.hit(r.offset(ox, oy), Hit::No),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autosave_radios_map_to_minutes() {
        assert_eq!(AutosavePrefs::radio_minutes("autosave_none"), Some(0));
        assert_eq!(AutosavePrefs::radio_minutes("autosave_int_1"), Some(15));
        assert_eq!(AutosavePrefs::radio_minutes("autosave_int_2"), Some(30));
        assert_eq!(AutosavePrefs::radio_minutes("autosave_int_3"), Some(60));
        assert_eq!(AutosavePrefs::radio_minutes("music"), None);
    }

    #[test]
    fn dates_from_unix_seconds() {
        assert_eq!(date_ru(0), "—");
        // 2026-12-19 20:41:00
        assert_eq!(date_ru(1_797_712_860), "19.12.26 20:41");
        assert_eq!(date_ru(951_782_400), "29.02.00 00:00");
    }

    #[test]
    fn format_fills_d_and_s_in_order() {
        let end = EndData {
            strings: HashMap::from([
                ("a;x".to_owned(), "%s нанято: %d".to_owned()),
                ("a;y".to_owned(), "100%% и %d".to_owned()),
            ]),
            save: WindowLayout::from_bytes(b"[window]\nwndrectwh = 0,0,1,1\n[/window]\n").unwrap(),
            load: WindowLayout::from_bytes(b"[window]\nwndrectwh = 0,0,1,1\n[/window]\n").unwrap(),
            confirm: WindowLayout::from_bytes(b"[window]\nwndrectwh = 0,0,1,1\n[/window]\n")
                .unwrap(),
        };
        assert_eq!(
            end.fmt("a;x", &["Шпионов".into(), "3".into()]),
            "Шпионов нанято: 3"
        );
        assert_eq!(end.fmt("a;nope", &[]), "a;nope");
        assert!(end.fmt("a;y", &["2".into()]).ends_with("и 2"));
    }
}
