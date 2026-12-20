//! Звук (Q24) — чистая логика без ECS: состояние музыки и выбор трека, громкости и ползунки окна настроек,
//! кому что говорить (вестник, рыцари, комментатор боя, вступление к бою BIS).
//!
//! * **Музыка** — три состояния `sounds.in2`: меню, карта (`world`), бой. Трек — случайный файл каталога
//!   состояния; бросок — поток [`Stream::Sound`] (21) от сида кампании и номера смены трека, подряд один и
//!   тот же не играет. Смена состояния — перекрёстное затухание (`game::sound`).
//! * **Громкости** — Музыка / Эффекты / Голоса, 0…100 и выключатель у каждой (окно настроек: «Музыка»,
//!   «Звуковые эффекты» из `prefs.in2`, строка «Голоса» — на месте «Поменять каналы»).
//! * **Комментатор** — голос маршала игрока в бою (`battle commentary/<событие>/<голос>`): заметки хода
//!   боя Q15 (бегство, сдача, гибель и плен маршала, подкрепления), пороги потерь и морали, пролом стены
//!   и ворот Q17.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::data::sounds::{BisSituation, SoundCatalog};
use crate::sim::army::{BattleKind, Fate, Side};
use crate::sim::battle::Note;
use crate::sim::endgame::{EndKind, EndTitle};
use crate::sim::rng::{SimRng, Stream};
use crate::sim::tables::Profession;

/// Состояние музыки (`[music]` в `sounds.in2`) и экраны концовок Q22 (`MusicOverride`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MusicState {
    Menu,
    World,
    Battle,
    /// Картина концовки «Победа!» (военная, императорская, малая).
    Victory,
    /// Картина концовки «Поражение!» (военное поражение, признание чужого императора).
    Defeat,
    /// Картина концовки «Отставка!».
    Retire,
    /// Окно «Счёт игры».
    Score,
}

/// Треки экранов концовок: в `sounds.in2` 1.05 только menu/world/battle, своей музыки у `CEndGameWnd` /
/// `CScoreWnd` нет (в exe строк о ней нет) — флаг ремейка: подобраны из 18 треков игры
/// (состояние-каталог, путь файла в `data/sounds.json`).
pub const END_MUSIC: [(MusicState, &str, &str); 4] = [
    (
        MusicState::Victory,
        "battle",
        "sound/music/battle/12_march_of_honor.ogg",
    ),
    (
        MusicState::Defeat,
        "world",
        "sound/music/world/06_knights_fall.ogg",
    ),
    (
        MusicState::Retire,
        "world",
        "sound/music/world/08_echo_in_eternity.ogg",
    ),
    (
        MusicState::Score,
        "battle",
        "sound/music/battle/09_pride_or_pain.ogg",
    ),
];

impl MusicState {
    pub fn key(self) -> &'static str {
        match self {
            MusicState::Menu => "menu",
            MusicState::World => "world",
            MusicState::Battle => "battle",
            MusicState::Victory => "victory",
            MusicState::Defeat => "defeat",
            MusicState::Retire => "retire",
            MusicState::Score => "score",
        }
    }

    /// Свой трек экрана концовки: (каталог `sounds.in2`, путь файла); `None` — случайный трек каталога
    /// [`MusicState::key`].
    pub fn fixed_track(self) -> Option<(&'static str, &'static str)> {
        END_MUSIC
            .iter()
            .find(|(s, _, _)| *s == self)
            .map(|&(_, dir, path)| (dir, path))
    }
}

/// Музыка картины концовки по её заголовку.
pub fn end_music(title: EndTitle) -> MusicState {
    match title {
        EndTitle::Victory => MusicState::Victory,
        EndTitle::Defeat => MusicState::Defeat,
        EndTitle::Retire => MusicState::Retire,
    }
}

/// Реплика вестника при открытии картины концовки (`Voice/Messages`): «Европа покорена», «вы император»,
/// «императором стал другой», «держава уничтожена». Малую победу вестник уже объявил событием ядра
/// (`kingdom advantages`), отставка — без реплики.
pub fn end_herald(kind: EndKind) -> Option<&'static str> {
    match kind {
        EndKind::MilitaryVictory => Some("coquer europe"),
        EndKind::Emperor => Some("won emperor"),
        EndKind::OtherEmperor => Some("loose emperor"),
        EndKind::MilitaryDefeat => Some("kingdom destroyed"),
        EndKind::Minor | EndKind::Retirement => None,
    }
}

/// Какая музыка нужна: экран меню — меню; боевой вид или идущий полевой бой игрока — бой; иначе карта.
/// `None` — не менять (окно настроек поверх партии, данные ещё грузятся).
pub fn music_state(menu: bool, in_game: bool, battle: bool) -> Option<MusicState> {
    if menu {
        Some(MusicState::Menu)
    } else if !in_game {
        None
    } else if battle {
        Some(MusicState::Battle)
    } else {
        Some(MusicState::World)
    }
}

/// Номер трека: бросок потока 21 (`nth` — сколько треков уже выбрано), без повтора предыдущего.
pub fn pick_track(
    seed: u64,
    state: MusicState,
    nth: u64,
    count: usize,
    last: Option<usize>,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    if count == 1 {
        return Some(0);
    }
    let idx = nth.wrapping_mul(4).wrapping_add(state as u64);
    let mut r = SimRng::stream(seed, Stream::Sound, idx);
    match last {
        Some(l) if l < count => {
            // из остальных count − 1
            let k = r.below(count as u64 - 1) as usize;
            Some(if k >= l { k + 1 } else { k })
        }
        _ => Some(r.below(count as u64) as usize),
    }
}

/// Канал звука (`channels.ini`, `[number]` — сколько одновременно).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Channel {
    Interface,
    Work,
    Attacks,
    Army,
    Feedback,
    Nature,
    Voice,
}

impl Channel {
    pub fn key(self) -> &'static str {
        match self {
            Channel::Interface => "interface",
            Channel::Work => "work",
            Channel::Attacks => "attacks",
            Channel::Army => "army",
            Channel::Feedback => "feedback",
            Channel::Nature => "nature",
            Channel::Voice => "voice",
        }
    }
}

/// Группа громкости.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bus {
    Music,
    Sfx,
    Voice,
}

/// Громкости окна настроек; хранятся в `localStorage` (`koh.sound`), на нативе — `saves/sound.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Volumes {
    pub music: u8,
    pub sfx: u8,
    pub voice: u8,
    pub music_on: bool,
    pub sfx_on: bool,
    pub voice_on: bool,
}

impl Default for Volumes {
    /// В `KoH.in2` 1.05 громкостей нет (настройки — в реестре): музыка тише эффектов, голоса громче —
    /// числа подобраны (флаг `SOUND_DEFAULTS`, docs/SOUND.md).
    fn default() -> Self {
        Self {
            music: 60,
            sfx: 75,
            voice: 90,
            music_on: true,
            sfx_on: true,
            voice_on: true,
        }
    }
}

/// Шаг стрелок ползунка.
pub const VOLUME_STEP: i32 = 10;

impl Volumes {
    /// Ползунок по имени контрола `prefs.in2` (`music_volume`, `sound_efx_volume`, `voice_volume`).
    pub fn slider(&self, name: &str) -> Option<u8> {
        Some(match name {
            "music_volume" => self.music,
            "sound_efx_volume" => self.sfx,
            "voice_volume" => self.voice,
            _ => return None,
        })
    }

    pub fn set_slider(&mut self, name: &str, v: i32) -> bool {
        let v = v.clamp(0, 100) as u8;
        let slot = match name {
            "music_volume" => &mut self.music,
            "sound_efx_volume" => &mut self.sfx,
            "voice_volume" => &mut self.voice,
            _ => return false,
        };
        *slot = v;
        true
    }

    /// Выключатель по имени контрола (`music`, `sound_efx`, `voices`).
    pub fn toggle_slot(&mut self, name: &str) -> Option<&mut bool> {
        Some(match name {
            "music" => &mut self.music_on,
            "sound_efx" => &mut self.sfx_on,
            "voices" => &mut self.voice_on,
            _ => return None,
        })
    }

    pub fn switch(&self, name: &str) -> Option<bool> {
        let mut c = *self;
        c.toggle_slot(name).map(|v| *v)
    }

    /// Множитель амплитуды группы: ползунок в квадрате (слух — логарифмический), 0 — если выключено.
    pub fn gain(&self, bus: Bus) -> f32 {
        let (v, on) = match bus {
            Bus::Music => (self.music, self.music_on),
            Bus::Sfx => (self.sfx, self.sfx_on),
            Bus::Voice => (self.voice, self.voice_on),
        };
        if !on {
            return 0.0;
        }
        let x = v as f32 / 100.0;
        x * x
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_json(s: &str) -> Option<Self> {
        serde_json::from_str(s).ok()
    }
}

/// Ширина стрелок ползунка `CBScrollBar` (`slider_arrow_*.rle`: 3 кадра по 17 px) и бегунка
/// (`slider_butt.rle`: 3 кадра по 18 px); задник `scroll_back.rle` — во всю ширину контрола.
pub const SLIDER_ARROW: f32 = 17.0;
pub const SLIDER_THUMB: f32 = 18.0;

/// Левый край бегунка (от левого края контрола) для значения 0…100.
pub fn slider_thumb_x(value: u8, width: f32) -> f32 {
    let track = (width - 2.0 * SLIDER_ARROW - SLIDER_THUMB).max(1.0);
    SLIDER_ARROW + track * value.min(100) as f32 / 100.0
}

/// Значение по щелчку в полосе (`x` — от левого края контрола).
pub fn slider_value_at(x: f32, width: f32) -> u8 {
    let track = (width - 2.0 * SLIDER_ARROW - SLIDER_THUMB).max(1.0);
    let t = (x - SLIDER_ARROW - SLIDER_THUMB / 2.0) / track;
    (t.clamp(0.0, 1.0) * 100.0).round() as u8
}

// ---------------------------------------------------------------------------------------------
// голоса рыцарей
// ---------------------------------------------------------------------------------------------

/// Каталог профессии в `Voice/Personalities/<N>/`.
pub fn profession_role(p: Profession) -> &'static str {
    match p {
        Profession::Marshal => "Marshal",
        Profession::Merchant => "Merchant",
        Profession::Cleric => "Cleric",
        Profession::Landlord => "Landlord",
        Profession::Builder => "Builder",
        Profession::Spy => "Spy",
    }
}

/// Приказ армии на карте → реплика маршала (`Personalities/<N>/Marshal/<событие>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarshalOrder {
    Walk,
    Attack,
    Siege,
    Pillage,
    Camp,
    Fortify,
    Stop,
    BuildShip,
    Board,
    Land,
}

impl MarshalOrder {
    pub fn voice(self) -> &'static str {
        match self {
            MarshalOrder::Walk => "walk",
            MarshalOrder::Attack => "attack",
            MarshalOrder::Siege => "siege",
            MarshalOrder::Pillage => "pillage",
            MarshalOrder::Camp => "camp",
            MarshalOrder::Fortify => "fortify",
            MarshalOrder::Stop => "stop",
            MarshalOrder::BuildShip => "build ship",
            MarshalOrder::Board => "board",
            MarshalOrder::Land => "land",
        }
    }
}

// ---------------------------------------------------------------------------------------------
// комментатор боя
// ---------------------------------------------------------------------------------------------

/// Срез боя для порогов комментатора (индекс — сторона: 0 атакующий, 1 защитник).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FightSnap {
    pub men0: [u32; 2],
    pub men: [u32; 2],
    /// Средняя мораль сражающихся (0…10), `None` — никого.
    pub morale: [Option<i64>; 2],
}

/// Потери стороны, после которых «тяжёлые потери» (доля от бойцов на вступлении).
pub const HEAVY_LOSS_PCT: u32 = 50;
/// Средняя мораль ниже — «мораль падает» (бегство с 4, `morale.csv retreat`).
pub const LOW_MORALE: i64 = 5;
/// Не чаще одной реплики комментатора за столько мс реального времени.
pub const COMMENT_GAP_MS: u64 = 5000;

fn who(side: Side, player: Side) -> &'static str {
    if side == player { "player" } else { "enemy" }
}

/// Пороги: тяжёлые потери и низкая мораль (каждое — один раз за бой; учёт — `fired`).
pub fn threshold_cues(
    now: &FightSnap,
    player: Side,
    fired: &mut BTreeMap<&'static str, bool>,
) -> Vec<&'static str> {
    let mut out = Vec::new();
    for (i, side) in [Side::Attacker, Side::Defender].into_iter().enumerate() {
        let me = side == player;
        let lost = now.men0[i].saturating_sub(now.men[i]);
        if now.men0[i] > 0 && lost * 100 >= now.men0[i] * HEAVY_LOSS_PCT {
            // в данных «enemy heavy loses», но «player heavy losses»
            let cue = if me {
                "player heavy losses"
            } else {
                "enemy heavy loses"
            };
            if !fired.insert(cue, true).unwrap_or(false) {
                out.push(cue);
            }
        }
        if now.morale[i].is_some_and(|m| m < LOW_MORALE) {
            let cue = if me {
                "player morale low"
            } else {
                "enemy morale low"
            };
            if !fired.insert(cue, true).unwrap_or(false) {
                out.push(cue);
            }
        }
    }
    out
}

/// Заметка хода боя → событие комментатора. `own_army` — подкрепление пришло армией игрока (иначе союзник).
pub fn note_cue(note: &Note, player: Side, own_army: bool) -> Option<&'static str> {
    Some(match note {
        Note::Fled { side, .. } | Note::Retreated { side, .. } => {
            if *side == player {
                "player fled"
            } else {
                "enemy fled"
            }
        }
        Note::Surrendered { side, .. } => {
            if *side == player {
                "player surrendered"
            } else {
                "enemy surrendered"
            }
        }
        Note::MarshalFell {
            side, fate, king, ..
        } => {
            let me = *side == player;
            match (me, *king, fate) {
                (_, _, Fate::Survives) => return None,
                (true, true, Fate::Killed) => "player king killed",
                (true, true, Fate::Captured) => "player king captured",
                (true, false, Fate::Killed) => "player knight killed",
                (true, false, Fate::Captured) => "player knight captured",
                (false, true, Fate::Killed) => "enemy king killed",
                (false, true, Fate::Captured) => "enemy king captured",
                (false, false, Fate::Killed) => "enemy knight killed",
                (false, false, Fate::Captured) => "enemy knight captured",
            }
        }
        Note::Reinforced { side, .. } => {
            if *side != player {
                "enemy reinforcement"
            } else if own_army {
                "player reinforcement"
            } else {
                "ally reinforcement"
            }
        }
        Note::Destroyed { .. } => return None,
    })
}

/// Осада Q17 в боевом виде: пролом / ворота — кто ломает (всегда атакующий).
pub fn siege_cue(gate: bool, player: Side) -> &'static str {
    match (who(Side::Attacker, player), gate) {
        ("player", false) => "player broke wall",
        ("player", true) => "player broke gate",
        (_, false) => "enemy broke wall",
        (_, true) => "enemy broke gate",
    }
}

// ---------------------------------------------------------------------------------------------
// вступление к бою (BIS)
// ---------------------------------------------------------------------------------------------

/// Ситуация `BIS.in2` для типа боя. Морской бой и высадка — без голосов в данных.
pub fn bis_situation(kind: BattleKind) -> Option<&'static str> {
    Some(match kind {
        BattleKind::OpenField => "open field",
        BattleKind::Plunder => "zone",
        BattleKind::TownAssault => "castle assault",
        BattleKind::RiverCross => "river crossing",
        BattleKind::CampAssault => "camp attack",
        BattleKind::FortifiedCampAssault => "fortified camp attack",
        BattleKind::Siege | BattleKind::Sea => return None,
    })
}

/// Кто враг для частей `ES*`: держава `k`, бунтовщики `r`, знаменитые `f`, лоялисты `l`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foe {
    Kingdom,
    Rebels,
    Famous,
    Loyalists,
}

impl Foe {
    fn key(self) -> &'static str {
        match self {
            Foe::Kingdom => "k",
            Foe::Rebels => "r",
            Foe::Famous => "f",
            Foe::Loyalists => "l",
        }
    }
}

/// Части вступления по `order` ситуации: ES1 — враг, ES2 — его подкрепление (если армий > 1), PS1 — наше
/// войско (`p`), PS2 — наше подкрепление, CS/WL/TW — замок, стены, башни. Части без клипов пропускаются.
pub fn bis_plan(
    sit: &BisSituation,
    foe: Foe,
    foe_armies: usize,
    own_armies: usize,
    walls: bool,
) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for part in &sit.order {
        let key = match part.as_str() {
            "ES1" => format!("ES1/{}", foe.key()),
            "ES2" if foe_armies > 1 => format!("ES2/{}", foe.key()),
            "PS1" => "PS1/p".to_owned(),
            "PS2" if own_armies > 1 => "PS2/p".to_owned(),
            "WL" | "TW" if !walls => continue,
            "ES2" | "PS2" => continue,
            other => other.to_owned(),
        };
        // знаменитых и лоялистов в части может не быть — тогда как бунтовщики, потом как держава
        let found = sit
            .parts
            .get(&key)
            .filter(|p| !p.files.is_empty())
            .or_else(|| {
                let (head, _) = key.split_once('/')?;
                ["r", "k"].iter().find_map(|k| {
                    sit.parts
                        .get(&format!("{head}/{k}"))
                        .filter(|p| !p.files.is_empty())
                })
            });
        if let Some(p) = found {
            out.push((key, p.files.clone()));
        }
    }
    out
}

/// Сколько клипов голосов в каталоге (для смоука и журнала).
pub fn voice_counts(c: &SoundCatalog) -> [(&'static str, usize); 6] {
    let sum = |m: &crate::data::sounds::VoiceSet| m.values().map(Vec::len).sum::<usize>();
    [
        ("confirm", c.confirm.values().map(sum).sum()),
        (
            "knights",
            c.knights.values().flat_map(|r| r.values()).map(sum).sum(),
        ),
        ("bis", {
            let mut all: Vec<&String> = c
                .bis
                .values()
                .flat_map(|s| s.parts.values())
                .flat_map(|p| &p.files)
                .collect();
            all.sort();
            all.dedup();
            all.len()
        }),
        ("commentary", c.commentary.values().map(sum).sum()),
        ("herald", sum(&c.herald)),
        ("mentor", sum(&c.mentor)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::sounds::BisPart;

    /// Экраны концовок (Q22): у каждого заголовка свой трек, у счёта — свой; треки есть в каталоге игры
    /// и звучат файлом с диска; вестник — существующие реплики `Voice/Messages`.
    #[test]
    fn end_screens_have_own_music_and_herald() {
        let b = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/web/assets/data/sounds.json"
        ))
        .expect("sounds.json");
        let c = SoundCatalog::from_json(&b).expect("каталог");
        let mut seen = std::collections::BTreeSet::new();
        for kind in EndKind::ALL {
            let m = end_music(kind.title());
            let (dir, path) = m.fixed_track().expect("свой трек");
            assert!(
                c.tracks(dir).iter().any(|t| t.path == path),
                "{path} нет в music.{dir}"
            );
            assert!(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("web/assets")
                    .join(path)
                    .exists()
            );
            seen.insert(path);
            if let Some(h) = end_herald(kind) {
                assert!(!c.herald(h).is_empty(), "реплики «{h}» нет");
            }
        }
        assert_eq!(seen.len(), 3, "победа, поражение и отставка — разные треки");
        let (_, score) = MusicState::Score.fixed_track().unwrap();
        assert!(!seen.contains(score), "у счёта игры свой трек");
        assert_eq!(end_music(EndTitle::Victory).key(), "victory");
    }

    #[test]
    fn music_state_rules() {
        assert_eq!(music_state(true, false, false), Some(MusicState::Menu));
        assert_eq!(music_state(true, true, true), Some(MusicState::Menu));
        assert_eq!(music_state(false, false, false), None);
        assert_eq!(music_state(false, true, false), Some(MusicState::World));
        assert_eq!(music_state(false, true, true), Some(MusicState::Battle));
        assert_eq!(MusicState::World.key(), "world");
        assert_eq!(MusicState::World.fixed_track(), None);
    }

    #[test]
    fn track_pick_is_seeded_and_never_repeats() {
        let a = pick_track(7, MusicState::World, 3, 9, None);
        assert_eq!(a, pick_track(7, MusicState::World, 3, 9, None));
        assert_eq!(pick_track(7, MusicState::Menu, 0, 1, Some(0)), Some(0));
        assert_eq!(pick_track(7, MusicState::Menu, 0, 0, None), None);
        let mut seen = [false; 9];
        let mut last = None;
        for n in 0..200 {
            let t = pick_track(42, MusicState::World, n, 9, last).unwrap();
            assert!(t < 9);
            assert_ne!(Some(t), last, "подряд один трек");
            seen[t] = true;
            last = Some(t);
        }
        assert!(seen.iter().all(|s| *s), "все треки карты звучат");
        // другие состояния — другой поток индексов
        let w: Vec<_> = (0..20)
            .map(|n| pick_track(1, MusicState::World, n, 8, None))
            .collect();
        let b: Vec<_> = (0..20)
            .map(|n| pick_track(1, MusicState::Battle, n, 8, None))
            .collect();
        assert_ne!(w, b);
    }

    #[test]
    fn volumes_roundtrip_and_gain() {
        let mut v = Volumes::default();
        assert!(v.set_slider("music_volume", 130));
        assert_eq!(v.music, 100);
        assert!(v.set_slider("voice_volume", -5));
        assert_eq!(v.voice, 0);
        assert!(!v.set_slider("x", 5));
        assert_eq!(v.gain(Bus::Music), 1.0);
        assert_eq!(v.gain(Bus::Voice), 0.0);
        *v.toggle_slot("music").unwrap() = false;
        assert_eq!(v.gain(Bus::Music), 0.0);
        assert_eq!(v.switch("music"), Some(false));
        assert_eq!(v.switch("rev_spkrs"), None);
        let s = v.to_json();
        assert_eq!(Volumes::from_json(&s), Some(v));
        // старый или частичный JSON — недостающее по умолчанию
        let p = Volumes::from_json(r#"{"music":10}"#).unwrap();
        assert_eq!(p.music, 10);
        assert_eq!(p.sfx, Volumes::default().sfx);
        assert!(Volumes::from_json("мусор").is_none());
    }

    #[test]
    fn slider_geometry_roundtrip() {
        // `music_volume` 162 px: стрелки по 20, бегунок 12
        for v in [0u8, 25, 50, 75, 100] {
            let x = slider_thumb_x(v, 162.0) + SLIDER_THUMB / 2.0;
            assert_eq!(slider_value_at(x, 162.0), v);
        }
        assert_eq!(slider_value_at(0.0, 162.0), 0);
        assert_eq!(slider_value_at(500.0, 162.0), 100);
        assert_eq!(slider_thumb_x(0, 162.0), SLIDER_ARROW);
    }

    #[test]
    fn commentary_thresholds_fire_once() {
        let mut fired = BTreeMap::new();
        let s = FightSnap {
            men0: [100, 100],
            men: [100, 40],
            morale: [Some(8), Some(3)],
        };
        let c = threshold_cues(&s, Side::Attacker, &mut fired);
        assert_eq!(c, vec!["enemy heavy loses", "enemy morale low"]);
        assert!(threshold_cues(&s, Side::Attacker, &mut fired).is_empty());
        let s2 = FightSnap { men: [49, 40], ..s };
        assert_eq!(
            threshold_cues(&s2, Side::Attacker, &mut fired),
            vec!["player heavy losses"]
        );
        // со стороны защитника то же — наоборот
        let mut f2 = BTreeMap::new();
        assert_eq!(
            threshold_cues(&s, Side::Defender, &mut f2),
            vec!["player heavy losses", "player morale low"]
        );
    }

    #[test]
    fn notes_to_cues() {
        let p = Side::Attacker;
        let fled = Note::Fled {
            side: Side::Defender,
            unit: 1,
        };
        assert_eq!(note_cue(&fled, p, false), Some("enemy fled"));
        let fell = Note::MarshalFell {
            side: Side::Attacker,
            army: 1,
            fate: Fate::Captured,
            king: true,
        };
        assert_eq!(note_cue(&fell, p, false), Some("player king captured"));
        let fell2 = Note::MarshalFell {
            side: Side::Defender,
            army: 2,
            fate: Fate::Killed,
            king: false,
        };
        assert_eq!(note_cue(&fell2, p, false), Some("enemy knight killed"));
        let ok = Note::MarshalFell {
            side: Side::Defender,
            army: 2,
            fate: Fate::Survives,
            king: false,
        };
        assert_eq!(note_cue(&ok, p, false), None);
        let r = Note::Reinforced {
            side: Side::Attacker,
            army: 3,
        };
        assert_eq!(note_cue(&r, p, true), Some("player reinforcement"));
        assert_eq!(note_cue(&r, p, false), Some("ally reinforcement"));
        assert_eq!(
            note_cue(&r, Side::Defender, false),
            Some("enemy reinforcement")
        );
        assert_eq!(siege_cue(false, Side::Attacker), "player broke wall");
        assert_eq!(siege_cue(true, Side::Defender), "enemy broke gate");
    }

    #[test]
    fn bis_plan_follows_order_and_falls_back() {
        let part = |f: &str| BisPart {
            files: vec![f.to_owned()],
            txt: String::new(),
        };
        let sit = BisSituation {
            order: ["CS", "WL", "TW", "ES1", "ES2", "PS1", "PS2"]
                .map(String::from)
                .to_vec(),
            parts: [
                ("CS", "c"),
                ("WL", "w"),
                ("TW", "t"),
                ("ES1/k", "k1"),
                ("ES1/r", "r1"),
                ("ES2/k", "k2"),
                ("PS1/p", "p1"),
            ]
            .into_iter()
            .map(|(k, f)| (k.to_owned(), part(f)))
            .collect(),
        };
        let keys = |v: Vec<(String, Vec<String>)>| {
            v.into_iter().map(|(_, f)| f[0].clone()).collect::<Vec<_>>()
        };
        assert_eq!(
            keys(bis_plan(&sit, Foe::Kingdom, 1, 1, true)),
            ["c", "w", "t", "k1", "p1"]
        );
        assert_eq!(
            keys(bis_plan(&sit, Foe::Kingdom, 2, 2, false)),
            ["c", "k1", "k2", "p1"]
        );
        // знаменитые без своих клипов — как бунтовщики
        assert_eq!(
            keys(bis_plan(&sit, Foe::Famous, 1, 1, false)),
            ["c", "r1", "p1"]
        );
        assert_eq!(
            bis_situation(BattleKind::TownAssault),
            Some("castle assault")
        );
        assert_eq!(bis_situation(BattleKind::Siege), None);
    }

    #[test]
    fn roles_and_orders() {
        assert_eq!(profession_role(Profession::Landlord), "Landlord");
        assert_eq!(MarshalOrder::BuildShip.voice(), "build ship");
    }
}
