//! Звук (Q24): музыка по состояниям, эффекты, голоса шести групп, громкости окна настроек.
//!
//! Данные — `data/sounds.json` и `sound/` (`web/prepare_sound_assets.py`), логика без ECS — [`crate::view::sound`],
//! устройство и привязки — `docs/SOUND.md`.
//!
//! * **Музыка** — меню / карта / бой (`sounds.in2`), трек — бросок потока 21, смена состояния — перекрёстное
//!   затухание [`MUSIC_FADE_SECS`]; концовки Q22 могут задать состояние через [`MusicOverride`].
//! * **Эффекты** — каналы `channels.ini` (сколько одновременно): интерфейс (щелчки, окна, новое событие),
//!   природа (дождь Q26 петлёй, гром, птицы), армия (шум боя на карте), удары/выстрелы/гибель в боевом виде,
//!   таран и камни Q17, стройка.
//! * **Голоса** — один канал (`voice = 1`): очередь [`VoiceQueue`]. Подтверждения отрядов (приказы боевого
//!   вида, найм), рыцари (найм, уровень, образование, приказы армии на карте, шпионы, плен), вступление к
//!   бою BIS, комментатор (заметки и пороги Q15, пролом и ворота Q17), вестник (события ядра, окна F1/F5/F7/F9),
//!   наставник (первое открытие окна — раз на браузер).
//! * **Громкости** — [`SoundSettings`] (`Volumes`), окно настроек (`front.rs`), `localStorage` `koh.sound`.
//!
//! Другие плагины просят звук через [`SoundRequests`]. Для смоука состояние уходит в атрибуты `<html>`:
//! `data-koh-music`, `data-koh-voice`, `data-koh-volumes`, `data-koh-sound` (счётчики).

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use bevy::asset::LoadState;
use bevy::audio::{
    AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource, PlaybackSettings, Volume,
};
use bevy::prelude::*;

use super::army::SelectedArmy;
use super::assets::RawBytes;
use super::battle_ui::BattleView;
use super::battle_view::{Phase, Scene};
use super::front::{Front, FrontInput, PrefRadio, PrefThumb, Screen};
use super::sim::{SimLog, SimTablesRes, SimWorldRes};
use super::ui::{OpenWindows, WinKind};
use crate::data::politmap::ProvinceId;
use crate::data::sounds::{ClipRef, SoundCatalog, Track, ogg_duration_secs};
use crate::sim::SimEvent;
use crate::sim::army::{ArmyEvent, ArmyState, BattleId, BattleKind, Side, Target};
use crate::sim::battle_rt::RtNote;
use crate::sim::battle::{Density, FState, FormKind};
use crate::sim::family::FamilyEvent;
use crate::sim::knights_world::CourtEvent;
use crate::sim::religion::ReligionEvent;
use crate::sim::rng::SimRng;
use crate::sim::siege::SiegeEvent;
use crate::sim::spies_world::SpyEvent;
use crate::view::atmosphere::MapWeather;
use crate::view::sound::{
    Bus, COMMENT_GAP_MS, Channel, FightSnap, Foe, MarshalOrder, MusicState, SLIDER_ARROW,
    VOLUME_STEP, Volumes, bis_plan, bis_situation, music_state, note_cue, pick_track,
    profession_role, siege_cue, slider_thumb_x, slider_value_at, threshold_cues, voice_counts,
};

/// Сколько реплика комментатора ждёт свободной очереди голосов, с.
const COMMENT_HOLD_SECS: f32 = 4.0;
/// Перекрёстное затухание музыки при смене состояния, с.
pub const MUSIC_FADE_SECS: f32 = 1.5;
/// Сколько голосов ждут в очереди (лишнее — отбрасывается).
const VOICE_QUEUE_CAP: usize = 4;
/// Голос, чей банк не загрузился за это время, — отбрасывается.
const VOICE_WAIT_SECS: f32 = 8.0;
/// Короткий эффект без конца воспроизведения (нет аудиовывода) — убираем через столько секунд.
const SFX_LIFETIME_SECS: f32 = 12.0;
/// Громкость петель: дождь, шум боя на карте, рукопашная в боевом виде.
const LOOP_RAIN: f32 = 0.55;
const LOOP_MAP_BATTLE: f32 = 0.5;
const LOOP_MELEE: f32 = 0.45;
/// Птицы над ясной картой: пауза между трелями, с.
const BIRDS_GAP: [f32; 2] = [9.0, 24.0];
/// Гром в дождь, с.
const THUNDER_GAP: [f32; 2] = [14.0, 40.0];

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SoundSettings(load_volumes()))
            .init_resource::<SoundStatus>()
            .init_resource::<SoundRequests>()
            .init_resource::<MusicOverride>()
            .init_resource::<VoiceQueue>()
            .init_resource::<SfxQueue>()
            .insert_resource(SoundRng(SimRng::new(0x51_24)))
            .add_systems(Startup, start_sound_loading)
            .add_systems(
                Update,
                (
                    finish_sound_loading,
                    persist_settings,
                    sync_pref_sound,
                    music_director,
                    front_sounds,
                    window_sounds,
                    event_sounds,
                    army_voices,
                    battle_sounds,
                    ambience,
                    take_requests,
                    play_sfx_queue,
                    play_voices,
                    apply_gains,
                    export_status,
                )
                    .chain()
                    .after(super::army_ui::ArmyUiSet),
            );
    }
}

// ---------------------------------------------------------------------------------------------
// ресурсы и компоненты
// ---------------------------------------------------------------------------------------------

/// Каталог звука (`data/sounds.json`).
#[derive(Resource)]
pub struct SoundData(pub SoundCatalog);

#[derive(Resource)]
struct SoundPending(Handle<RawBytes>);

/// Громкости окна настроек (сохраняются при изменении).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundSettings(pub Volumes);

/// Что звучит — для журнала и смоука.
#[derive(Resource, Debug, Default)]
pub struct SoundStatus {
    pub music: Option<MusicState>,
    pub track: Option<String>,
    pub tracks_started: u32,
    pub last_voice: Option<String>,
    pub voices: u32,
    pub sfx: u32,
    pub loops: BTreeSet<&'static str>,
    pub audio_out: bool,
}

/// Состояние музыки, заданное извне (экраны концовок Q22); `None` — по экрану и бою.
#[derive(Resource, Debug, Default)]
pub struct MusicOverride(pub Option<MusicState>);

/// Просьбы о звуке от других плагинов.
#[derive(Resource, Debug, Default)]
pub struct SoundRequests(pub Vec<SoundCue>);

#[derive(Debug, Clone)]
pub enum SoundCue {
    /// Эффект: ключ каталога `sfx` (`interface`, `nature/lightning`…) и канал.
    Sfx(String, Channel),
    /// Вестник: событие `Voice/Messages/<событие>`.
    Herald(String),
    /// Наставник: глава `tutorial/mentor`.
    Mentor(String),
}

/// Группа громкости и множитель звучащей сущности (итог = ползунок × `base` × `fade`).
#[derive(Component, Debug, Clone, Copy)]
struct Gain {
    bus: Bus,
    base: f32,
    fade: f32,
}

#[derive(Component)]
struct MusicTrack {
    out: bool,
}

#[derive(Component)]
struct SfxTag {
    ch: Channel,
    born: f32,
}

#[derive(Component)]
struct LoopTag {
    key: &'static str,
    want: bool,
}

#[derive(Component)]
struct VoiceTag {
    ends: f32,
}

/// Голос в очереди.
#[derive(Debug, Clone)]
struct VoiceItem {
    clip: String,
    what: String,
    queued: f32,
}

#[derive(Resource, Default)]
pub struct VoiceQueue {
    q: VecDeque<VoiceItem>,
    banks: HashMap<String, Handle<RawBytes>>,
    clips: HashMap<String, (Handle<AudioSource>, f32)>,
}

#[derive(Resource, Default)]
struct SfxQueue(Vec<(String, Channel, f32)>);

#[derive(Resource)]
struct SoundRng(SimRng);

impl SoundRng {
    fn pick<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        (!v.is_empty()).then(|| &v[self.0.below(v.len() as u64) as usize])
    }

    fn secs(&mut self, [lo, hi]: [f32; 2]) -> f32 {
        lo + (hi - lo) * (self.0.below(1000) as f32 / 1000.0)
    }
}

impl VoiceQueue {
    /// В очередь: `clips` — варианты (`банк:индекс`), берётся случайный. `low` — отбросить, если голос занят.
    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        rng: &mut SoundRng,
        assets: &AssetServer,
        cat: &SoundCatalog,
        clips: &[String],
        what: &str,
        low: bool,
        now: f32,
    ) -> bool {
        let Some(clip) = rng.pick(clips) else {
            return false;
        };
        if self.q.len() >= VOICE_QUEUE_CAP || (low && !self.q.is_empty()) {
            return false;
        }
        self.prefetch(assets, cat, clip);
        self.q.push_back(VoiceItem {
            clip: clip.clone(),
            what: what.to_owned(),
            queued: now,
        });
        true
    }

    fn prefetch(&mut self, assets: &AssetServer, cat: &SoundCatalog, clip: &str) {
        let Some(r) = ClipRef::parse(clip) else {
            return;
        };
        if let Some(b) = cat.banks.get(&r.bank) {
            self.banks
                .entry(r.bank)
                .or_insert_with(|| assets.load(b.path.clone()));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// загрузка и хранение громкостей
// ---------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
const STORAGE_KEY: &str = "koh.sound";

fn load_volumes() -> Volumes {
    #[cfg(target_arch = "wasm32")]
    let raw = web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(STORAGE_KEY).ok().flatten());
    #[cfg(not(target_arch = "wasm32"))]
    let raw = std::fs::read_to_string(std::path::Path::new("saves").join("sound.json")).ok();
    raw.as_deref()
        .and_then(Volumes::from_json)
        .unwrap_or_default()
}

fn save_volumes(v: &Volumes) {
    let json = v.to_json();
    #[cfg(target_arch = "wasm32")]
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(STORAGE_KEY, &json);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = std::fs::create_dir_all("saves");
        let _ = std::fs::write(std::path::Path::new("saves").join("sound.json"), json);
    }
}

fn start_sound_loading(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(SoundPending(assets.load("data/sounds.json")));
}

fn finish_sound_loading(
    mut commands: Commands,
    pending: Option<Res<SoundPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
) {
    let Some(p) = pending else { return };
    if let Some(LoadState::Failed(e)) = assets.get_load_state(&p.0) {
        error!("q24: data/sounds.json не загрузился: {e}");
        commands.remove_resource::<SoundPending>();
        return;
    }
    let Some(b) = raw.get(&p.0) else { return };
    commands.remove_resource::<SoundPending>();
    match SoundCatalog::from_json(&b.0) {
        Ok(cat) => {
            let tracks: Vec<String> = cat
                .music
                .iter()
                .map(|(k, v)| format!("{k} {}", v.len()))
                .collect();
            let voices: Vec<String> = voice_counts(&cat)
                .iter()
                .map(|(k, n)| format!("{k} {n}"))
                .collect();
            info!(
                "q24: звук — музыка [{}], эффектов {} каталогов, голоса [{}], банков {}",
                tracks.join(", "),
                cat.sfx.len(),
                voices.join(", "),
                cat.banks.len()
            );
            commands.insert_resource(SoundData(cat));
        }
        Err(e) => error!("q24: sounds.json: {e}"),
    }
}

fn persist_settings(settings: Res<SoundSettings>, mut last: Local<Option<Volumes>>) {
    if *last == Some(settings.0) {
        return;
    }
    if last.is_some() {
        save_volumes(&settings.0);
        info!(
            "q24: громкость музыка {}{} / эффекты {}{} / голоса {}{}",
            settings.0.music,
            if settings.0.music_on {
                ""
            } else {
                " (выкл)"
            },
            settings.0.sfx,
            if settings.0.sfx_on { "" } else { " (выкл)" },
            settings.0.voice,
            if settings.0.voice_on {
                ""
            } else {
                " (выкл)"
            },
        );
    }
    *last = Some(settings.0);
}

// ---------------------------------------------------------------------------------------------
// окно настроек (`front::spawn_prefs`)
// ---------------------------------------------------------------------------------------------

/// Подпись строки «Голоса» (вместо `prefs;pr_reverse` — своей строки в текстах игры нет).
pub const VOICES_LABEL: &str = "Голоса";

/// Кружок окна настроек, которым правит звук (`music`, `sound_efx`, `voices`).
pub fn is_sound_switch(name: &str) -> bool {
    Volumes::default().switch(name).is_some()
}

/// Щелчок по выключателю звука; `false` — это не звуковой переключатель.
pub fn toggle_pref(settings: &mut SoundSettings, name: &str) -> bool {
    match settings.0.toggle_slot(name) {
        Some(v) => {
            *v = !*v;
            true
        }
        None => false,
    }
}

/// Щелчок по ползунку `name` в точке `x` от его левого края (`w` — ширина): стрелки — ±шаг, полоса —
/// значение под курсором.
pub fn click_slider(settings: &mut SoundSettings, name: &str, x: f32, w: f32) {
    let Some(v) = settings.0.slider(name) else {
        return;
    };
    let to = if x < SLIDER_ARROW {
        v as i32 - VOLUME_STEP
    } else if x >= w - SLIDER_ARROW {
        v as i32 + VOLUME_STEP
    } else {
        slider_value_at(x, w) as i32
    };
    settings.0.set_slider(name, to);
}

/// Бегунки и кружки звука в окне настроек — по [`SoundSettings`].
fn sync_pref_sound(
    settings: Res<SoundSettings>,
    mut thumbs: Query<(&PrefThumb, &mut Transform)>,
    mut radios: Query<(&PrefRadio, &mut Sprite)>,
) {
    for (t, mut tf) in &mut thumbs {
        let Some(v) = settings.0.slider(&t.name) else {
            continue;
        };
        let x = t.x + slider_thumb_x(v, t.w);
        if tf.translation.x != x {
            tf.translation.x = x;
        }
    }
    for (r, mut sprite) in &mut radios {
        let Some(on) = settings.0.switch(&r.0) else {
            continue;
        };
        let frame = if on { 1.0 } else { 0.0 };
        let want = Some(Rect::new(0.0, frame * 16.0, 17.0, frame * 16.0 + 16.0));
        if sprite.rect != want {
            sprite.rect = want;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// музыка
// ---------------------------------------------------------------------------------------------

/// Идёт ли полевой бой игрока на карте (не осада) — музыка боя и шум боя.
fn player_field_battle(w: &crate::sim::SimWorld) -> Option<BattleId> {
    let k = w.player?;
    w.armies.battles.iter().find_map(|(&id, b)| {
        let mine = b.attacker_kingdom == Some(k)
            || b.defender_kingdom == Some(k)
            || b.attackers
                .iter()
                .chain(&b.defenders)
                .any(|a| w.armies.get(*a).is_some_and(|x| x.owner == Some(k)));
        (mine && b.kind != BattleKind::Siege && w.combat.fights.contains_key(&id)).then_some(id)
    })
}

#[allow(clippy::too_many_arguments)]
fn music_director(
    mut commands: Commands,
    time: Res<Time>,
    data: Option<Res<SoundData>>,
    front: Res<Front>,
    scene: Res<Scene>,
    world: Option<Res<SimWorldRes>>,
    forced: Res<MusicOverride>,
    assets: Res<AssetServer>,
    mut status: ResMut<SoundStatus>,
    mut tracks: Query<(Entity, &MusicTrack, &mut Gain)>,
    mut cur: Local<Option<(Entity, MusicState, usize)>>,
    mut nth: Local<u64>,
) {
    let Some(data) = data else { return };
    let dt = time.delta_secs();
    let menu = front.visible() && front.screen() != Some(Screen::Prefs);
    let in_game = world.is_some() && !front.visible();
    let battle = scene.battle.is_some()
        || world
            .as_ref()
            .is_some_and(|w| player_field_battle(&w.0).is_some());
    let want = forced
        .0
        .or_else(|| music_state(menu, in_game, battle))
        .or(status.music);
    // затухание уходящих, нарастание нового
    for (e, t, mut g) in &mut tracks {
        if t.out {
            g.fade -= dt / MUSIC_FADE_SECS;
            if g.fade <= 0.0 {
                commands.entity(e).despawn();
            }
        } else if g.fade < 1.0 {
            g.fade = (g.fade + dt / MUSIC_FADE_SECS).min(1.0);
        }
    }
    let Some(want) = want else { return };
    let alive = cur.is_some_and(|(e, _, _)| tracks.contains(e));
    let same = cur.is_some_and(|(_, s, _)| s == want);
    if alive && same {
        return;
    }
    let last = cur.filter(|(_, s, _)| *s == want).map(|(_, _, i)| i);
    if let Some((e, _, _)) = *cur
        && let Ok((_, _, _)) = tracks.get(e)
    {
        commands.entity(e).insert(MusicTrack { out: true });
    }
    // экраны концовок — свой трек из каталога состояния; остальные — случайный трек каталога
    let list: Vec<&Track> = match want.fixed_track() {
        Some((dir, path)) => data
            .0
            .tracks(dir)
            .iter()
            .filter(|t| t.path == path)
            .collect(),
        None => data.0.tracks(want.key()).iter().collect(),
    };
    let seed = world.as_ref().map_or(0, |w| w.seed);
    let Some(i) = pick_track(seed, want, *nth, list.len(), last) else {
        *cur = None;
        return;
    };
    *nth += 1;
    let t = list[i];
    // новое состояние — с затуханием, следующий трек того же — сразу
    let fade = if same { 1.0 } else { 0.0 };
    let e = commands
        .spawn((
            AudioPlayer::new(assets.load::<AudioSource>(t.path.clone())),
            PlaybackSettings::DESPAWN.with_volume(Volume::SILENT),
            MusicTrack { out: false },
            Gain {
                bus: Bus::Music,
                base: 1.0,
                fade,
            },
            Name::new("music"),
        ))
        .id();
    *cur = Some((e, want, i));
    status.music = Some(want);
    status.track = Some(t.title.clone());
    status.tracks_started += 1;
    info!("q24: музыка {} → «{}»", want.key(), t.title);
}

// ---------------------------------------------------------------------------------------------
// интерфейс: меню, окна
// ---------------------------------------------------------------------------------------------

/// Щелчок в меню; уход из партии в главное меню — «прощание» вестника; вход в партию — «добро пожаловать».
#[allow(clippy::too_many_arguments)]
fn front_sounds(
    time: Res<Time>,
    front: Res<Front>,
    input: Res<FrontInput>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<SoundData>>,
    assets: Res<AssetServer>,
    mut sfx: ResMut<SfxQueue>,
    mut voices: ResMut<VoiceQueue>,
    mut rng: ResMut<SoundRng>,
    mut last: Local<Option<Option<Screen>>>,
    mut welcomed: Local<Option<(u64, Option<usize>)>>,
) {
    if front.visible() && input.click {
        sfx.0.push(("interface".into(), Channel::Interface, 0.8));
    }
    let Some(data) = data else { return };
    let now = time.elapsed_secs();
    let screen = front.screen();
    if let Some(prev) = *last
        && prev != screen
    {
        if prev.is_none() && screen == Some(Screen::Main) {
            voices.push(
                &mut rng,
                &assets,
                &data.0,
                data.0.herald("goodbye"),
                "вестник: goodbye",
                false,
                now,
            );
        }
        if prev.is_none() && screen == Some(Screen::Prefs) {
            voices.push(
                &mut rng,
                &assets,
                &data.0,
                data.0.herald("preferences"),
                "вестник: preferences",
                true,
                now,
            );
        }
    }
    *last = Some(screen);
    if let Some(w) = world
        && !front.visible()
    {
        let key = (w.seed, w.player);
        if *welcomed != Some(key) {
            *welcomed = Some(key);
            voices.push(
                &mut rng,
                &assets,
                &data.0,
                data.0.herald("welcome"),
                "вестник: welcome",
                false,
                now,
            );
        }
    }
}

/// Вестник у окон F1/F5/F6/F7/F9 и легенды политвида (в `Messages` есть их реплики).
fn herald_for_window(k: WinKind) -> Option<&'static str> {
    Some(match k {
        WinKind::Library => "royal library",
        WinKind::Dynasty => "royal dynasty",
        WinKind::Advantages => "kingdom advantages",
        WinKind::Ranking => "kingdom rankings",
        WinKind::Economy => "gold",
        _ => return None,
    })
}

/// Наставник: первая страница главы обучения при первом открытии окна (раз на браузер).
fn mentor_for_window(k: WinKind) -> Option<&'static str> {
    Some(match k {
        WinKind::Court => "royal court",
        WinKind::Diplomacy => "diplomacy agreements",
        WinKind::Religion => "economy piety",
        WinKind::Recruit => "warfare recruit",
        WinKind::Army => "warfare moving",
        WinKind::Town => "economy structures",
        WinKind::Province => "economy town resources",
        WinKind::Lead => "warfare fighting",
        WinKind::Overview => "dynasty territory",
        _ => return None,
    })
}

const MENTOR_KEY: &str = "koh.mentor";

fn mentor_seen() -> BTreeSet<String> {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|s| s.get_item(MENTOR_KEY).ok().flatten())
            .map(|s| s.split('|').map(str::to_owned).collect())
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = MENTOR_KEY;
        BTreeSet::new()
    }
}

fn mentor_mark(seen: &BTreeSet<String>) {
    #[cfg(target_arch = "wasm32")]
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let v: Vec<&str> = seen.iter().map(String::as_str).collect();
        let _ = s.set_item(MENTOR_KEY, &v.join("|"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = seen;
}

#[allow(clippy::too_many_arguments)]
fn window_sounds(
    time: Res<Time>,
    open: Res<OpenWindows>,
    data: Option<Res<SoundData>>,
    assets: Res<AssetServer>,
    mut sfx: ResMut<SfxQueue>,
    mut voices: ResMut<VoiceQueue>,
    mut rng: ResMut<SoundRng>,
    mut last: Local<Vec<WinKind>>,
    mut seen: Local<Option<BTreeSet<String>>>,
) {
    if *last == open.0 {
        return;
    }
    let Some(data) = data else {
        *last = open.0.clone();
        return;
    };
    let now = time.elapsed_secs();
    let seen = seen.get_or_insert_with(mentor_seen);
    let opened: Vec<WinKind> = open
        .0
        .iter()
        .copied()
        .filter(|k| !last.contains(k))
        .collect();
    let closed = last.iter().any(|k| !open.0.contains(k));
    for k in &opened {
        // новое событие Q20 — свой звук; остальное — щелчок
        sfx.0.push(("interface".into(), Channel::Interface, 0.8));
        if let Some(h) = herald_for_window(*k) {
            voices.push(
                &mut rng,
                &assets,
                &data.0,
                data.0.herald(h),
                &format!("вестник: {h}"),
                true,
                now,
            );
        } else if let Some(m) = mentor_for_window(*k)
            && seen.insert(m.to_owned())
        {
            mentor_mark(seen);
            voices.push(
                &mut rng,
                &assets,
                &data.0,
                data.0.mentor(m),
                &format!("наставник: {m}"),
                true,
                now,
            );
        }
    }
    if opened.is_empty() && closed {
        sfx.0.push(("interface".into(), Channel::Interface, 0.6));
    }
    *last = open.0.clone();
}

// ---------------------------------------------------------------------------------------------
// события ядра → вестник, рыцари, эффекты
// ---------------------------------------------------------------------------------------------

/// Реплика вестника на событие ядра (только касающиеся игрока `k`).
fn herald_for_event(e: &SimEvent, w: &crate::sim::SimWorld, k: usize) -> Option<&'static str> {
    let owns = |p: ProvinceId| w.province(p).is_some_and(|s| s.owner == Some(k));
    Some(match e {
        SimEvent::BuildingDone { province, .. } if owns(*province) => "construction ends",
        SimEvent::AuthorityOver { province } if owns(*province) => "assimilation over",
        SimEvent::RebelsRose { kingdom, .. } if *kingdom == k => "rebellion",
        SimEvent::LoyalistsRose { kingdom, .. } if *kingdom == k => "loyalists",
        SimEvent::AdvantageGained { kingdom, .. } if *kingdom == k => "gained advantage",
        SimEvent::AdvantageLost { kingdom, .. } if *kingdom == k => "lost advantage",
        SimEvent::MinorVictory { kingdom } if *kingdom == k => "kingdom advantages",
        SimEvent::Court(CourtEvent::Died { kingdom, .. }) if *kingdom == k => "knight killed",
        SimEvent::Court(CourtEvent::CaughtSpy { kingdom }) if *kingdom == k => "spy revealed",
        SimEvent::Court(CourtEvent::Captured { by, .. }) if *by == k => "capture",
        SimEvent::Family(FamilyEvent::Born { kingdom, .. }) if *kingdom == k => "child born",
        SimEvent::Family(FamilyEvent::KingDied { kingdom, .. }) if *kingdom == k => "kind dead",
        SimEvent::Family(FamilyEvent::Married { a, b, .. }) if *a == k || *b == Some(k) => {
            "royal dynasty"
        }
        SimEvent::Religion(ReligionEvent::Excommunicated { kingdom, .. }) if *kingdom == k => {
            "excommunication"
        }
        SimEvent::Religion(ReligionEvent::Converted { kingdom, .. }) if *kingdom == k => {
            "conversion over"
        }
        SimEvent::Religion(ReligionEvent::CrusadeStarted { leader, target })
            if *leader == k || *target == k =>
        {
            "crusade"
        }
        SimEvent::Spy(SpyEvent::ArmiesRevolt { kingdom, .. }) if *kingdom == k => "army revolt",
        SimEvent::Army(ArmyEvent::BattleStarted { battle, kind, .. }) => {
            let b = w.armies.battles.get(battle)?;
            if b.defender_kingdom != Some(k) {
                return None;
            }
            if *kind == BattleKind::Siege {
                "castle siege"
            } else {
                "enemy army"
            }
        }
        SimEvent::Army(ArmyEvent::BattleEnded { battle, winner, .. }) => {
            let r = w
                .combat
                .reports
                .iter()
                .rev()
                .find(|r| r.battle == *battle)?;
            let side = if r.sides[0].kingdom == Some(k) {
                Side::Attacker
            } else if r.sides[1].kingdom == Some(k) {
                Side::Defender
            } else {
                return None;
            };
            if side == *winner {
                "battle won"
            } else {
                "battle lost"
            }
        }
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
fn event_sounds(
    time: Res<Time>,
    log: Res<SimLog>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<SoundData>>,
    assets: Res<AssetServer>,
    mut sfx: ResMut<SfxQueue>,
    mut voices: ResMut<VoiceQueue>,
    mut rng: ResMut<SoundRng>,
    mut seen: Local<u64>,
    mut owned: Local<Option<(u64, BTreeSet<ProvinceId>)>>,
    mut wars: Local<Option<BTreeSet<(usize, usize)>>>,
) {
    let (Some(world), Some(data)) = (world, data) else {
        *seen = log.pushed;
        return;
    };
    let w = &world.0;
    let cat = &data.0;
    let now = time.elapsed_secs();
    let Some(k) = w.player else { return };
    for (_, e) in log.since(&mut seen) {
        if let Some(h) = herald_for_event(e, w, k) {
            voices.push(
                &mut rng,
                &assets,
                cat,
                cat.herald(h),
                &format!("вестник: {h}"),
                false,
                now,
            );
        }
        let knight = |id: u32, role: &str, ev: &str| {
            (
                cat.knight(cat.personality(id), role, ev),
                format!("рыцарь {id}: {role}/{ev}"),
            )
        };
        let line = match e {
            SimEvent::Court(CourtEvent::Hired {
                kingdom,
                knight: id,
            }) if *kingdom == k => w.kingdoms[k]
                .court
                .get(*id)
                .map(|kn| knight(*id, profession_role(kn.profession), "greet")),
            SimEvent::Court(CourtEvent::LevelUp {
                kingdom,
                knight: id,
                ..
            }) if *kingdom == k => Some(knight(*id, "Marshal", "level up")),
            SimEvent::Court(CourtEvent::Educated {
                kingdom,
                knight: id,
                ..
            }) if *kingdom == k => w.kingdoms[k]
                .court
                .get(*id)
                .map(|kn| knight(*id, profession_role(kn.profession), "educate")),
            SimEvent::Court(CourtEvent::SpyPlaced {
                kingdom,
                knight: id,
                ..
            }) if *kingdom == k => Some(knight(*id, "Spy", "infiltrate success")),
            SimEvent::Court(CourtEvent::SpyCaught {
                kingdom,
                knight: id,
                ..
            }) if *kingdom == k => Some(knight(*id, "Spy", "caught")),
            SimEvent::Court(CourtEvent::Captured {
                kingdom,
                knight: id,
                ..
            }) if *kingdom == k => Some(knight(*id, "Prisoner", "own knight captured")),
            _ => None,
        };
        if let Some((clips, what)) = line {
            voices.push(&mut rng, &assets, cat, clips, &what, false, now);
        }
        // эффекты стройки и подъёма города
        match e {
            SimEvent::BuildingDone { province, .. }
                if w.province(*province).is_some_and(|p| p.owner == Some(k)) =>
            {
                sfx.0
                    .push(("struct/castle/atease".into(), Channel::Feedback, 0.7));
            }
            SimEvent::TownUpgraded { province, .. }
                if w.province(*province).is_some_and(|p| p.owner == Some(k)) =>
            {
                sfx.0.push(("struct/place".into(), Channel::Work, 0.7));
            }
            SimEvent::Siege(SiegeEvent::GateDown { .. }) => {
                sfx.0.push((
                    "units/battering_ram/hit_wood_gate".into(),
                    Channel::Attacks,
                    0.8,
                ));
            }
            SimEvent::Siege(SiegeEvent::Breach { .. }) => {
                sfx.0.push((
                    "units/arrows/stone_ball/stone".into(),
                    Channel::Attacks,
                    0.8,
                ));
            }
            _ => {}
        }
    }
    // взятые и потерянные города — по владениям (без вестей при загрузке и смене державы)
    let mine: BTreeSet<ProvinceId> = w
        .provinces
        .iter()
        .filter(|p| p.owner == Some(k))
        .map(|p| p.id)
        .collect();
    let key = w.seed ^ (k as u64) << 48;
    if let Some((ok, prev)) = owned.as_ref()
        && *ok == key
        && prev.symmetric_difference(&mine).count() <= 2
    {
        if mine.difference(prev).next().is_some() {
            voices.push(
                &mut rng,
                &assets,
                cat,
                cat.herald("got castle"),
                "вестник: got castle",
                false,
                now,
            );
            sfx.0
                .push(("struct/castle/captured".into(), Channel::Feedback, 0.8));
        }
        if prev.difference(&mine).next().is_some() {
            voices.push(
                &mut rng,
                &assets,
                cat,
                cat.herald("lost castle"),
                "вестник: lost castle",
                false,
                now,
            );
            sfx.0
                .push(("struct/castle/danger".into(), Channel::Feedback, 0.8));
        }
    }
    *owned = Some((key, mine));
    // объявленные войны
    let ours: BTreeSet<(usize, usize)> = w
        .wars
        .iter()
        .copied()
        .filter(|(a, b)| *a == k || *b == k)
        .collect();
    if let Some(prev) = wars.as_ref()
        && ours.difference(prev).next().is_some()
        && ours.len() <= prev.len() + 2
    {
        voices.push(
            &mut rng,
            &assets,
            cat,
            cat.herald("declared war"),
            "вестник: declared war",
            false,
            now,
        );
    }
    *wars = Some(ours);
}

// ---------------------------------------------------------------------------------------------
// армии на карте: приказы маршалу, найм
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ArmySig {
    state: u8,
    target: Option<Target>,
    at_sea: bool,
    squads: usize,
}

fn army_sig(a: &crate::sim::army::Army) -> ArmySig {
    ArmySig {
        state: match a.state {
            ArmyState::Idle | ArmyState::BuildingShip { .. } => 0,
            ArmyState::Marching => 1,
            ArmyState::Camping { .. } => 2,
            ArmyState::Fortified { .. } => 3,
            ArmyState::InBattle(_) => 5,
        },
        target: a.target,
        at_sea: a.at_sea,
        squads: a.squads.len() + a.engines.len(),
    }
}

/// Что маршал отвечает на смену приказа (по выбранной армии игрока).
fn order_of(prev: ArmySig, now: ArmySig) -> Option<MarshalOrder> {
    if now.at_sea != prev.at_sea {
        return Some(if now.at_sea && matches!(prev.state, 2 | 3) {
            // из лагеря на корабль — построили свой
            MarshalOrder::BuildShip
        } else if now.at_sea {
            MarshalOrder::Board
        } else {
            MarshalOrder::Land
        });
    }
    if now.state != prev.state {
        match now.state {
            2 => return Some(MarshalOrder::Camp),
            3 => return Some(MarshalOrder::Fortify),
            _ => {}
        }
    }
    if now.target != prev.target
        && let Some(t) = now.target
    {
        return Some(match t {
            Target::Province(_) | Target::Point(..) | Target::Camp(_) | Target::Quay(_) => {
                MarshalOrder::Walk
            }
            Target::Army(_) | Target::Town(_) => MarshalOrder::Attack,
            Target::Siege(_) => MarshalOrder::Siege,
            Target::Zone(..) => MarshalOrder::Pillage,
        });
    }
    if prev.state == 1 && now.state == 0 && prev.target.is_some() && now.target.is_none() {
        return Some(MarshalOrder::Stop);
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn army_voices(
    time: Res<Time>,
    world: Option<Res<SimWorldRes>>,
    tables: Option<Res<SimTablesRes>>,
    data: Option<Res<SoundData>>,
    selected: Res<SelectedArmy>,
    assets: Res<AssetServer>,
    mut voices: ResMut<VoiceQueue>,
    mut rng: ResMut<SoundRng>,
    mut last: Local<BTreeMap<u32, ArmySig>>,
) {
    let (Some(world), Some(tables), Some(data)) = (world, tables, data) else {
        return;
    };
    let w = &world.0;
    let cat = &data.0;
    let Some(k) = w.player else { return };
    let now_s = time.elapsed_secs();
    let mut next = BTreeMap::new();
    for a in w.armies.of_kingdom(k) {
        let sig = army_sig(a);
        if let Some(prev) = last.get(&a.id).copied() {
            if selected.0 == Some(a.id)
                && let Some(m) = a.marshal
                && let Some(o) = order_of(prev, sig)
            {
                let v = cat.personality(m);
                voices.push(
                    &mut rng,
                    &assets,
                    cat,
                    cat.knight(v, "Marshal", o.voice()),
                    &format!("маршал {m}: {}", o.voice()),
                    false,
                    now_s,
                );
            }
            // найм: отряд пришёл в армию — отвечает его голос
            if sig.squads > prev.squads
                && let Some(s) = a.squads.last()
            {
                let unit = &tables.0.army.def(s.unit).id;
                voices.push(
                    &mut rng,
                    &assets,
                    cat,
                    cat.unit_ack(unit, "ack_place_squad"),
                    &format!("отряд {unit}: нанят"),
                    true,
                    now_s,
                );
            }
        }
        next.insert(a.id, sig);
    }
    *last = next;
}

// ---------------------------------------------------------------------------------------------
// бой: вступление, подтверждения, комментатор, звуки раундов
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct BattleTrack {
    battle: Option<BattleId>,
    notes: usize,
    round: u32,
    fired: BTreeMap<&'static str, bool>,
    last_comment: f32,
    /// Реплика, ждущая свободной очереди голосов (клич и подтверждения идут раньше): (событие, когда).
    pending_comment: Option<(&'static str, f32)>,
    phase: Option<Phase>,
    sel: Option<(usize, Vec2, crate::sim::battle::Formation)>,
}

fn snap(f: &crate::sim::battle::Fight) -> FightSnap {
    let mut s = FightSnap::default();
    for (i, side) in [Side::Attacker, Side::Defender].into_iter().enumerate() {
        s.men0[i] = f.side_start(side);
        s.men[i] = f.side_men(side);
        let m: Vec<i64> = f
            .fighters
            .iter()
            .filter(|x| x.side == side && x.state == FState::Fighting && x.src.targetable())
            .map(|x| x.morale)
            .collect();
        s.morale[i] = (!m.is_empty()).then(|| m.iter().sum::<i64>() / m.len() as i64);
    }
    s
}

/// Ответ отряда на смену построения (`ack_*` подтверждений).
fn form_ack(
    prev: &crate::sim::battle::Formation,
    now: &crate::sim::battle::Formation,
) -> Option<&'static str> {
    if now.kind != prev.kind {
        return Some(match now.kind {
            FormKind::Line => "ack_form_line",
            FormKind::Square => "ack_form_square",
            FormKind::Wedge => "ack_form_triangle",
        });
    }
    if now.density != prev.density {
        return Some(match now.density {
            Density::Wide => "ack_form_widen",
            _ => "ack_form_tie",
        });
    }
    if now.facing != prev.facing {
        let d = (now.facing as i32 - prev.facing as i32).rem_euclid(8);
        return Some(if d <= 4 {
            "ack_form_wheelright"
        } else {
            "ack_form_wheelleft"
        });
    }
    if now.stand_ground != prev.stand_ground {
        return Some(if now.stand_ground {
            "ack_stand_ground_on"
        } else {
            "ack_walk"
        });
    }
    if now.hold_fire != prev.hold_fire {
        return Some("ack_stop");
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn battle_sounds(
    time: Res<Time>,
    world: Option<Res<SimWorldRes>>,
    tables: Option<Res<SimTablesRes>>,
    data: Option<Res<SoundData>>,
    scene: Res<Scene>,
    view: Res<BattleView>,
    open: Res<OpenWindows>,
    log: Res<SimLog>,
    assets: Res<AssetServer>,
    mut sfx: ResMut<SfxQueue>,
    mut voices: ResMut<VoiceQueue>,
    mut rng: ResMut<SoundRng>,
    mut t: Local<BattleTrack>,
    mut seen: Local<u64>,
) {
    let (Some(world), Some(tables), Some(data)) = (world, tables, data) else {
        return;
    };
    let w = &world.0;
    let cat = &data.0;
    let now = time.elapsed_secs();
    let Some(k) = w.player else { return };
    // какой бой слушаем: боевой вид, иначе панель Q15 боя игрока
    let watched = scene
        .battle
        .or(view.battle.filter(|_| open.is_open(WinKind::Battle)));
    let siege_events: Vec<SiegeEvent> = log
        .since(&mut seen)
        .iter()
        .filter_map(|(_, e)| match e {
            SimEvent::Siege(s) => Some(s.clone()),
            _ => None,
        })
        .collect();
    if watched != t.battle {
        *t = BattleTrack {
            battle: watched,
            ..default()
        };
        if let Some(bid) = watched
            && let Some(f) = w.combat.fights.get(&bid)
        {
            t.notes = f.notes.len();
            t.round = f.round;
        }
    }
    let (Some(bid), Some(b)) = (watched, watched.and_then(|b| w.armies.battles.get(&b))) else {
        return;
    };
    let Some(f) = w.combat.fights.get(&bid) else {
        return;
    };
    let own = |a: u32| w.armies.get(a).is_some_and(|x| x.owner == Some(k));
    let player = if b.attackers.iter().any(|a| own(*a)) || b.attacker_kingdom == Some(k) {
        Side::Attacker
    } else {
        Side::Defender
    };
    // голос комментатора — маршал игрока в бою
    let marshal = f
        .armies
        .iter()
        .find(|a| a.side == player && a.kingdom == Some(k))
        .and_then(|a| a.marshal);
    let voice = cat.personality(marshal.unwrap_or(0));
    let in_view = scene.battle == Some(bid);

    // вступление BIS — при входе в боевой вид (развёртывание)
    if in_view && t.phase.is_none() {
        t.phase = Some(scene.phase);
        if scene.phase == Phase::Deploy
            && let Some(sit) = bis_situation(b.kind)
        {
            let role = if player == Side::Attacker {
                "Attacker"
            } else {
                "Defender"
            };
            let foe_armies: Vec<_> = if player == Side::Attacker {
                &b.defenders
            } else {
                &b.attackers
            }
            .iter()
            .filter_map(|a| w.armies.get(*a))
            .collect();
            let foe = match foe_armies.first().and_then(|a| a.rebel) {
                Some(r) if r.loyalist => Foe::Loyalists,
                Some(r) if r.famous => Foe::Famous,
                Some(_) => Foe::Rebels,
                None => Foe::Kingdom,
            };
            let own_n = if player == Side::Attacker {
                &b.attackers
            } else {
                &b.defenders
            }
            .len();
            if let Some(s) = cat.bis.get(&format!("{role}/{sit}")) {
                for (part, clips) in bis_plan(s, foe, foe_armies.len(), own_n, b.garrison) {
                    let txt = s.parts.get(&part).map_or("", |p| p.txt.as_str());
                    voices.push(
                        &mut rng,
                        &assets,
                        cat,
                        &clips,
                        &format!("BIS {role}/{sit}/{part}: {txt}"),
                        false,
                        now,
                    );
                }
            }
        }
    }
    if in_view {
        // развёртывание → бой: клич отряда игрока
        if t.phase == Some(Phase::Deploy)
            && scene.phase == Phase::Fight
            && let Some(x) = f
                .fighters
                .iter()
                .find(|x| x.side == player && x.src.army().is_some_and(own))
        {
            let unit = &tables.0.army.def(x.unit).id;
            voices.push(
                &mut rng,
                &assets,
                cat,
                cat.unit_ack(unit, "ack_charge"),
                &format!("отряд {unit}: ack_charge"),
                false,
                now,
            );
        }
        t.phase = Some(scene.phase);
        // приказы выбранному отряду
        let sel = scene
            .selected
            .and_then(|i| Some((i, scene.figs.get(i)?.to, f.fighters.get(i)?.formation)));
        if let (Some((pi, pto, pform)), Some((i, to, form))) = (t.sel, sel)
            && pi == i
            && let Some(x) = f.fighters.get(i)
        {
            let unit = &tables.0.army.def(x.unit).id;
            let ack = if to != pto {
                Some(if scene.phase == Phase::Deploy {
                    "ack_place_squad"
                } else {
                    "ack_walk"
                })
            } else {
                form_ack(&pform, &form)
            };
            if let Some(a) = ack {
                voices.push(
                    &mut rng,
                    &assets,
                    cat,
                    cat.unit_ack(unit, a),
                    &format!("отряд {unit}: {a}"),
                    true,
                    now,
                );
            }
        }
        t.sel = sel;
        // звуки раунда: удары, выстрелы, гибель
        if f.round != t.round && scene.phase == Phase::Fight {
            t.round = f.round;
            let mut fights = 0;
            let mut shots = 0;
            // realtime-бой (Q28): слышно тех, кто бьётся или стрелял в последнюю секунду с небольшим
            let rt = w.rt_battle(bid);
            let recent = |at: u64| rt.is_some_and(|rt| at > 0 && at + 1500 > rt.now());
            for (i, x) in f.fighters.iter().enumerate() {
                if x.state != FState::Fighting {
                    continue;
                }
                let unit = &tables.0.army.def(x.unit).id;
                let d = tables.0.army.def(x.unit);
                let volley = rt.is_none_or(|rt| {
                    rt.notes
                        .iter()
                        .any(|n| n.1 as usize == i && n.2 == RtNote::Volley && recent(n.0))
                });
                let melee = rt.is_none_or(|rt| rt.squads.get(i).is_some_and(|s| recent(s.contact_ms)));
                if !volley && !melee {
                    continue;
                }
                if d.ctk_ranged > 0 && volley && shots < 2 {
                    if let Some(key) = cat.unit_sfx.get(unit).and_then(|m| m.get("shoot")) {
                        sfx.0.push((key.clone(), Channel::Attacks, 0.6));
                        shots += 1;
                    }
                } else if fights < 2
                    && melee
                    && let Some(key) = cat.unit_sfx.get(unit).and_then(|m| m.get("fight"))
                {
                    sfx.0.push((key.clone(), Channel::Attacks, 0.6));
                    fights += 1;
                }
            }
            if let Some(x) = f
                .fighters
                .iter()
                .enumerate()
                .filter(|(i, _)| {
                    rt.is_none_or(|rt| {
                        rt.squads
                            .get(*i)
                            .and_then(|s| s.losses.last())
                            .is_some_and(|&t| recent(t))
                    })
                })
                .map(|(_, x)| x)
                .find(|x| x.men < x.men0 && x.state != FState::Left)
                && let Some(key) = cat
                    .unit_sfx
                    .get(&tables.0.army.def(x.unit).id)
                    .and_then(|m| m.get("die"))
            {
                sfx.0.push((key.clone(), Channel::Army, 0.5));
            }
        }
    }
    // комментатор: заметки, пороги, осада
    let mut cues: Vec<&'static str> = Vec::new();
    for (_, n) in f.notes.iter().skip(t.notes) {
        let own_army = match n {
            crate::sim::battle::Note::Reinforced { army, .. } => own(*army),
            _ => false,
        };
        cues.extend(note_cue(n, player, own_army));
    }
    t.notes = f.notes.len();
    cues.extend(threshold_cues(&snap(f), player, &mut t.fired));
    for s in &siege_events {
        match s {
            SiegeEvent::Breach { battle, .. } if *battle == bid => {
                cues.push(siege_cue(false, player))
            }
            SiegeEvent::GateDown { battle, .. } if *battle == bid => {
                cues.push(siege_cue(true, player))
            }
            _ => {}
        }
    }
    // реплика низкого приоритета: пока очередь голосов занята, ждёт (не дольше `COMMENT_HOLD_SECS`),
    // а не пропадает вместе с паузой `COMMENT_GAP_MS` — иначе в коротком бою комментатор мог молчать
    if let Some(cue) = cues.first() {
        t.pending_comment = Some((cue, now));
    }
    if t.pending_comment
        .is_some_and(|(_, at)| now - at > COMMENT_HOLD_SECS)
    {
        t.pending_comment = None;
    }
    if let Some((cue, _)) = t.pending_comment
        && (now - t.last_comment) * 1000.0 >= COMMENT_GAP_MS as f32
        && voices.push(
            &mut rng,
            &assets,
            cat,
            cat.comment(voice, cue),
            &format!("комментатор {voice}: {cue}"),
            true,
            now,
        )
    {
        t.last_comment = now;
        t.pending_comment = None;
    }
}

// ---------------------------------------------------------------------------------------------
// петли и природа
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn ambience(
    mut commands: Commands,
    time: Res<Time>,
    data: Option<Res<SoundData>>,
    world: Option<Res<SimWorldRes>>,
    front: Res<Front>,
    scene: Res<Scene>,
    weather: Option<Res<super::atmosphere::WeatherNow>>,
    atmo: Res<super::atmosphere::AtmoSettings>,
    assets: Res<AssetServer>,
    mut loops: Query<(Entity, &mut LoopTag, &mut Gain)>,
    mut sfx: ResMut<SfxQueue>,
    mut rng: ResMut<SoundRng>,
    mut status: ResMut<SoundStatus>,
    mut timers: Local<(f32, f32)>,
) {
    let Some(data) = data else { return };
    let cat = &data.0;
    let dt = time.delta_secs();
    let in_game = world.is_some() && !front.visible();
    let paused = world.as_ref().is_some_and(|w| w.clock.paused);
    let map = in_game && scene.battle.is_none();
    let wx = weather.map_or(MapWeather::Clear, |w| w.weather);
    let rain = map && atmo.clouds_rain && wx == MapWeather::Rain;
    let map_battle = map
        && world
            .as_ref()
            .is_some_and(|w| player_field_battle(&w.0).is_some());
    let melee = in_game && scene.battle.is_some() && scene.phase == Phase::Fight;
    let want: [(&'static str, bool, f32); 3] = [
        ("nature/rain_loops", rain, LOOP_RAIN),
        ("army/wv_battle", map_battle && !paused, LOOP_MAP_BATTLE),
        ("squad_loops/infantry/melee", melee, LOOP_MELEE),
    ];
    for (key, on, base) in want {
        let have = loops.iter_mut().find(|(_, l, _)| l.key == key);
        match have {
            Some((_, mut l, _)) => l.want = on,
            None if on => {
                if let Some(f) = rng.pick(cat.sfx(key)) {
                    commands.spawn((
                        AudioPlayer::new(assets.load::<AudioSource>(f.clone())),
                        PlaybackSettings::LOOP.with_volume(Volume::SILENT),
                        LoopTag { key, want: true },
                        Gain {
                            bus: Bus::Sfx,
                            base,
                            fade: 0.0,
                        },
                        Name::new("sound loop"),
                    ));
                    info!("q24: петля {key}");
                }
            }
            None => {}
        }
    }
    status.loops.clear();
    for (e, l, mut g) in &mut loops {
        if l.want {
            g.fade = (g.fade + dt / 1.2).min(1.0);
            status.loops.insert(l.key);
        } else {
            g.fade -= dt / 1.2;
            if g.fade <= 0.0 {
                commands.entity(e).despawn();
            }
        }
    }
    // гром в дождь, птицы в ясную погоду
    let (thunder, birds) = &mut *timers;
    if rain && !paused {
        *thunder -= dt;
        if *thunder <= 0.0 {
            *thunder = rng.secs(THUNDER_GAP);
            sfx.0
                .push(("nature/lightning".into(), Channel::Nature, 0.7));
        }
    } else {
        *thunder = rng.secs([4.0, 10.0]);
    }
    if map && !paused && wx == MapWeather::Clear {
        *birds -= dt;
        if *birds <= 0.0 {
            *birds = rng.secs(BIRDS_GAP);
            let key = if rng.0.below(2) == 0 {
                "nature/field"
            } else {
                "nature/wood"
            };
            sfx.0.push((key.into(), Channel::Nature, 0.3));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// проигрывание
// ---------------------------------------------------------------------------------------------

fn take_requests(
    time: Res<Time>,
    data: Option<Res<SoundData>>,
    assets: Res<AssetServer>,
    mut req: ResMut<SoundRequests>,
    mut sfx: ResMut<SfxQueue>,
    mut voices: ResMut<VoiceQueue>,
    mut rng: ResMut<SoundRng>,
) {
    let Some(data) = data else { return };
    let now = time.elapsed_secs();
    for c in req.0.drain(..) {
        match c {
            SoundCue::Sfx(k, ch) => sfx.0.push((k, ch, 0.8)),
            SoundCue::Herald(h) => {
                voices.push(
                    &mut rng,
                    &assets,
                    &data.0,
                    data.0.herald(&h),
                    &format!("вестник: {h}"),
                    false,
                    now,
                );
            }
            SoundCue::Mentor(m) => {
                voices.push(
                    &mut rng,
                    &assets,
                    &data.0,
                    data.0.mentor(&m),
                    &format!("наставник: {m}"),
                    false,
                    now,
                );
            }
        }
    }
}

/// Эффекты из очереди: не больше `channels.ini` на канал; живут до конца звука (или [`SFX_LIFETIME_SECS`]).
#[allow(clippy::too_many_arguments)]
fn play_sfx_queue(
    mut commands: Commands,
    time: Res<Time>,
    data: Option<Res<SoundData>>,
    assets: Res<AssetServer>,
    settings: Res<SoundSettings>,
    mut queue: ResMut<SfxQueue>,
    mut rng: ResMut<SoundRng>,
    mut status: ResMut<SoundStatus>,
    playing: Query<(Entity, &SfxTag)>,
) {
    let now = time.elapsed_secs();
    let mut busy: BTreeMap<Channel, u32> = BTreeMap::new();
    for (e, s) in &playing {
        if now - s.born > SFX_LIFETIME_SECS {
            commands.entity(e).despawn();
        } else {
            *busy.entry(s.ch).or_default() += 1;
        }
    }
    let Some(data) = data else {
        queue.0.clear();
        return;
    };
    for (key, ch, base) in queue.0.drain(..) {
        if !settings.0.sfx_on || settings.0.sfx == 0 {
            continue;
        }
        let n = busy.entry(ch).or_default();
        if *n >= data.0.limit(ch.key()) {
            continue;
        }
        let Some(f) = rng.pick(data.0.sfx(&key)) else {
            continue;
        };
        *n += 1;
        commands.spawn((
            AudioPlayer::new(assets.load::<AudioSource>(f.clone())),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.0.gain(Bus::Sfx) * base)),
            SfxTag { ch, born: now },
            Gain {
                bus: Bus::Sfx,
                base,
                fade: 1.0,
            },
        ));
        status.sfx += 1;
    }
}

/// Голоса по одному (`channels.ini voice = 1`): клип собирается из банка, когда банк загружен.
#[allow(clippy::too_many_arguments)]
fn play_voices(
    mut commands: Commands,
    time: Res<Time>,
    data: Option<Res<SoundData>>,
    settings: Res<SoundSettings>,
    raw: Res<Assets<RawBytes>>,
    mut sources: ResMut<Assets<AudioSource>>,
    assets: Res<AssetServer>,
    mut queue: ResMut<VoiceQueue>,
    mut status: ResMut<SoundStatus>,
    playing: Query<(Entity, &VoiceTag)>,
) {
    let now = time.elapsed_secs();
    let mut busy = false;
    for (e, v) in &playing {
        if now > v.ends {
            // конец клипа (или нет аудиовывода — сущность сама не уйдёт)
            commands.entity(e).despawn();
        } else {
            busy = true;
        }
    }
    let Some(data) = data else { return };
    let cat = &data.0;
    if !settings.0.voice_on || settings.0.voice == 0 {
        queue.q.clear();
        return;
    }
    if busy {
        return;
    }
    while let Some(item) = queue.q.front().cloned() {
        let Some(r) = ClipRef::parse(&item.clip) else {
            queue.q.pop_front();
            continue;
        };
        let Some(bank) = cat.banks.get(&r.bank) else {
            queue.q.pop_front();
            continue;
        };
        let cached = queue.clips.get(&item.clip).cloned();
        let (handle, secs) = match cached {
            Some(c) => c,
            None => {
                let h = queue
                    .banks
                    .entry(r.bank.clone())
                    .or_insert_with(|| assets.load(bank.path.clone()))
                    .clone();
                if let Some(LoadState::Failed(e)) = assets.get_load_state(&h) {
                    warn!("q24: банк {} не загрузился: {e}", bank.path);
                    queue.q.pop_front();
                    continue;
                }
                let Some(bytes) = raw.get(&h) else {
                    if now - item.queued > VOICE_WAIT_SECS {
                        queue.q.pop_front();
                        continue;
                    }
                    return;
                };
                let Some(clip) = bank.clip(&bytes.0, r.index) else {
                    queue.q.pop_front();
                    continue;
                };
                let secs = ogg_duration_secs(&clip, 22050).unwrap_or(3.0);
                let h = sources.add(AudioSource { bytes: clip.into() });
                queue.clips.insert(item.clip.clone(), (h.clone(), secs));
                (h, secs)
            }
        };
        queue.q.pop_front();
        commands.spawn((
            AudioPlayer::new(handle),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.0.gain(Bus::Voice))),
            VoiceTag {
                ends: now + secs + 0.25,
            },
            Gain {
                bus: Bus::Voice,
                base: 1.0,
                fade: 1.0,
            },
            Name::new("voice"),
        ));
        status.voices += 1;
        status.last_voice = Some(item.what.clone());
        info!("q24: голос {} ({:.1} с) — {}", item.clip, secs, item.what);
        return;
    }
}

/// Громкость звучащего = ползунок группы × множитель × затухание.
fn apply_gains(
    settings: Res<SoundSettings>,
    mut q: Query<(&Gain, &mut AudioSink)>,
    mut status: ResMut<SoundStatus>,
) {
    for (g, mut sink) in &mut q {
        let v = settings.0.gain(g.bus) * g.base * g.fade.clamp(0.0, 1.0);
        if (sink.volume().to_linear() - v).abs() > 1e-3 {
            sink.set_volume(Volume::Linear(v));
        }
        status.audio_out = true;
    }
}

/// Состояние звука — в атрибуты `<html>` (смоук: звука в headless не слышно, проверяем, что играет).
fn export_status(status: Res<SoundStatus>, settings: Res<SoundSettings>, mut last: Local<String>) {
    let music = match (&status.music, &status.track) {
        (Some(s), Some(t)) => format!("{}:{t}", s.key()),
        _ => String::new(),
    };
    let voice = status.last_voice.clone().unwrap_or_default();
    let counts = format!(
        "tracks={} voices={} sfx={} loops={} out={}",
        status.tracks_started,
        status.voices,
        status.sfx,
        status.loops.iter().copied().collect::<Vec<_>>().join("+"),
        status.audio_out
    );
    let vols = settings.0.to_json();
    let sig = format!("{music}|{voice}|{counts}|{vols}");
    if *last == sig {
        return;
    }
    *last = sig;
    #[cfg(target_arch = "wasm32")]
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = root.set_attribute("data-koh-music", &music);
        let _ = root.set_attribute("data-koh-voice", &voice);
        let _ = root.set_attribute("data-koh-sound", &counts);
        let _ = root.set_attribute("data-koh-volumes", &vols);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (music, voice, counts, vols);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::battle::Formation;

    fn sig(state: u8, target: Option<Target>) -> ArmySig {
        ArmySig {
            state,
            target,
            at_sea: false,
            squads: 3,
        }
    }

    #[test]
    fn marshal_orders_from_state_changes() {
        let idle = sig(0, None);
        assert_eq!(
            order_of(idle, sig(1, Some(Target::Province(5)))),
            Some(MarshalOrder::Walk)
        );
        assert_eq!(
            order_of(idle, sig(1, Some(Target::Siege(5)))),
            Some(MarshalOrder::Siege)
        );
        assert_eq!(
            order_of(idle, sig(1, Some(Target::Zone(5, 1)))),
            Some(MarshalOrder::Pillage)
        );
        assert_eq!(
            order_of(idle, sig(1, Some(Target::Army(2)))),
            Some(MarshalOrder::Attack)
        );
        assert_eq!(order_of(idle, sig(2, None)), Some(MarshalOrder::Camp));
        assert_eq!(
            order_of(sig(1, Some(Target::Province(5))), sig(0, None)),
            Some(MarshalOrder::Stop)
        );
        let mut sea = idle;
        sea.at_sea = true;
        assert_eq!(order_of(idle, sea), Some(MarshalOrder::Board));
        assert_eq!(order_of(idle, idle), None);
    }

    #[test]
    fn formation_acks() {
        let a = Formation::default();
        let mut b = a;
        b.kind = FormKind::Wedge;
        assert_eq!(form_ack(&a, &b), Some("ack_form_triangle"));
        let mut c = a;
        c.facing = 7;
        assert_eq!(form_ack(&a, &c), Some("ack_form_wheelleft"));
        c.facing = 1;
        assert_eq!(form_ack(&a, &c), Some("ack_form_wheelright"));
        let mut d = a;
        d.stand_ground = true;
        assert_eq!(form_ack(&a, &d), Some("ack_stand_ground_on"));
        assert_eq!(form_ack(&a, &a), None);
    }

    #[test]
    fn window_heralds_and_mentor_are_disjoint() {
        for k in WinKind::ALL {
            assert!(
                herald_for_window(k).is_none() || mentor_for_window(k).is_none(),
                "{k:?}"
            );
        }
        assert_eq!(herald_for_window(WinKind::Library), Some("royal library"));
    }
}
