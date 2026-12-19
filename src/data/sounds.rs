//! Звук (Q24): `data/sounds.json` (собирает `web/prepare_sound_assets.py`) и разбор конфигов звука.
//!
//! `Defs/Sounds/sounds.in2` — текстовый INI (4 строки, не бинарь): секция `[music]`, ключи `menu`, `world`,
//! `battle` → каталоги `sounds/music/<state>`; трек состояния — любой файл каталога (выбор — `view::sound`).
//! `Defs/Sounds/channels.ini` — `[number]`: сколько звуков канала звучит одновременно (interface 2, work 2,
//! attacks 4, army 3, feedback 2, nature 2, voice 1). Голоса лежат банками `*.vbank`: у всех клипов один и тот
//! же заголовок Vorbis (моно 22 кГц), банк = заголовок один раз + звуковые страницы клипов; клип для
//! проигрывания — [`BankDef::clip`].

use std::collections::BTreeMap;

use serde::Deserialize;

/// Секции простого INI KoH: `[секция]`, `ключ = значение`, `;` — комментарий. Повтор ключа — последний.
pub fn parse_flat_ini(text: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut sec: Option<String> = None;
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if !name.starts_with('/') {
                let name = name.trim().to_owned();
                out.entry(name.clone()).or_default();
                sec = Some(name);
            }
            continue;
        }
        if let (Some(s), Some((k, v))) = (&sec, line.split_once('=')) {
            out.get_mut(s)
                .expect("секция создана выше")
                .insert(k.trim().to_owned(), v.trim().to_owned());
        }
    }
    out
}

/// `sounds.in2` → состояние музыки → каталог (`menu` → `sounds/music/menu`).
pub fn music_dirs(sounds_in2: &str) -> BTreeMap<String, String> {
    parse_flat_ini(sounds_in2)
        .remove("music")
        .unwrap_or_default()
}

/// `channels.ini` → канал → сколько звуков сразу.
pub fn channel_limits(channels_ini: &str) -> BTreeMap<String, u32> {
    parse_flat_ini(channels_ini)
        .remove("number")
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(k, v)| Some((k, v.parse().ok()?)))
        .collect()
}

/// Трек музыки.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Track {
    pub path: String,
    pub title: String,
}

/// `CIniSoundDef` (`Sounds/struct/*/*.in2`): случайная волна по весам, пауза `times` мс.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LoopDef {
    pub files: Vec<String>,
    pub probs: Vec<u64>,
    pub times: [u64; 2],
}

/// Банк голосов: файл, длина заголовка Vorbis, клипы `[смещение, длина]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BankDef {
    pub path: String,
    pub header: usize,
    pub clips: Vec<[usize; 2]>,
}

impl BankDef {
    /// Клип `i` как самостоятельный Ogg Vorbis: страницы заголовка + страницы клипа (серийный номер у
    /// всех страниц банка один — `prepare_sound_assets.py`, `BANK_SERIAL`).
    pub fn clip(&self, bank: &[u8], i: usize) -> Option<Vec<u8>> {
        let [off, len] = *self.clips.get(i)?;
        let head = bank.get(..self.header)?;
        let body = bank.get(off..off.checked_add(len)?)?;
        let mut v = Vec::with_capacity(head.len() + body.len());
        v.extend_from_slice(head);
        v.extend_from_slice(body);
        Some(v)
    }
}

/// Длительность Ogg Vorbis, с: гранула последней страницы / частота. `None` — не Ogg.
pub fn ogg_duration_secs(bytes: &[u8], rate: u32) -> Option<f32> {
    let last = bytes.windows(4).rposition(|w| w == b"OggS")?;
    let g = bytes.get(last + 6..last + 14)?;
    let gran = i64::from_le_bytes(g.try_into().ok()?);
    (gran > 0 && rate > 0).then(|| gran as f32 / rate as f32)
}

/// Ссылка на клип голоса: `банк:индекс` (`confirm/melee_sword:3`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClipRef {
    pub bank: String,
    pub index: usize,
}

impl ClipRef {
    pub fn parse(s: &str) -> Option<Self> {
        let (bank, i) = s.rsplit_once(':')?;
        Some(Self {
            bank: bank.to_owned(),
            index: i.parse().ok()?,
        })
    }
}

/// Часть вступления к бою (BIS): клипы и английский текст.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct BisPart {
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub txt: String,
}

/// Ситуация BIS (`Attacker/open field`): порядок частей и сами части (`ES1/k`, `PS1/p`, `CS`…).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct BisSituation {
    pub order: Vec<String>,
    pub parts: BTreeMap<String, BisPart>,
}

/// Голоса: событие → клипы.
pub type VoiceSet = BTreeMap<String, Vec<String>>;

/// `data/sounds.json`.
#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
#[serde(default)]
pub struct SoundCatalog {
    /// Разобранный `sounds.in2` (для сверки).
    pub sounds_in2: BTreeMap<String, BTreeMap<String, String>>,
    /// Состояние (`menu` / `world` / `battle`) → треки.
    pub music: BTreeMap<String, Vec<Track>>,
    pub channels: BTreeMap<String, u32>,
    /// Каталог `Sounds/…` в slug (`nature/rain_loops`) → файлы.
    pub sfx: BTreeMap<String, Vec<String>>,
    pub loops: BTreeMap<String, LoopDef>,
    /// Отряд-голос (`Melee Sword`) → `ack_*` → клипы.
    pub confirm: BTreeMap<String, VoiceSet>,
    /// Голос (`1`…) → профессия (`Marshal`) → событие (`attack`) → клипы.
    pub knights: BTreeMap<String, BTreeMap<String, VoiceSet>>,
    /// Голос → событие комментатора (`enemy fled`) → клипы.
    pub commentary: BTreeMap<String, VoiceSet>,
    pub commentary_events: Vec<String>,
    /// Вестник: событие (`battle won`) → клипы.
    pub herald: VoiceSet,
    /// `Attacker/open field` → ситуация.
    pub bis: BTreeMap<String, BisSituation>,
    /// Наставник: глава (`warfare hire`) → клипы.
    pub mentor: VoiceSet,
    /// Голоса рыцарей и комментатора, что есть в вебе (`[1, 2, 3, 4]` из 15).
    pub personalities: Vec<u32>,
    pub banks: BTreeMap<String, BankDef>,
    /// Отряд (`swordsman`) → голос подтверждений (`Melee Sword`), колонка `Voice` в `Units.txt`.
    pub unit_voice: BTreeMap<String, String>,
    /// Отряд → звук (`die`, `fight`, `shoot`, `sq_march`, `sq_run`, `sq_charge`, `sq_melee_fight`) → ключ `sfx`.
    pub unit_sfx: BTreeMap<String, BTreeMap<String, String>>,
}

impl SoundCatalog {
    pub fn from_json(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }

    pub fn tracks(&self, state: &str) -> &[Track] {
        self.music.get(state).map_or(&[], Vec::as_slice)
    }

    pub fn sfx(&self, key: &str) -> &[String] {
        self.sfx.get(key).map_or(&[], Vec::as_slice)
    }

    /// Звук отряда (`die`, `fight`…) → файлы.
    pub fn unit_sfx(&self, unit: &str, what: &str) -> &[String] {
        self.unit_sfx
            .get(unit)
            .and_then(|m| m.get(what))
            .map_or(&[], |k| self.sfx(k))
    }

    /// Подтверждение отряда (`ack_walk`) — по голосу из `Units.txt`.
    pub fn unit_ack(&self, unit: &str, ack: &str) -> &[String] {
        self.unit_voice
            .get(unit)
            .and_then(|v| self.confirm.get(v))
            .and_then(|m| m.get(ack))
            .map_or(&[], Vec::as_slice)
    }

    /// Голос рыцаря-личности `voice` (номер из [`Self::personalities`]).
    pub fn knight(&self, voice: u32, role: &str, event: &str) -> &[String] {
        self.knights
            .get(&voice.to_string())
            .and_then(|r| r.get(role))
            .and_then(|e| e.get(event))
            .map_or(&[], Vec::as_slice)
    }

    pub fn comment(&self, voice: u32, event: &str) -> &[String] {
        self.commentary
            .get(&voice.to_string())
            .and_then(|e| e.get(event))
            .map_or(&[], Vec::as_slice)
    }

    pub fn herald(&self, event: &str) -> &[String] {
        self.herald.get(event).map_or(&[], Vec::as_slice)
    }

    pub fn mentor(&self, topic: &str) -> &[String] {
        self.mentor.get(topic).map_or(&[], Vec::as_slice)
    }

    /// Голос-личность рыцаря: один из имеющихся в вебе, по id (у одного рыцаря всегда один голос).
    pub fn personality(&self, knight: u32) -> u32 {
        match self.personalities.len() {
            0 => 1,
            n => self.personalities[knight as usize % n],
        }
    }

    pub fn limit(&self, channel: &str) -> u32 {
        self.channels.get(channel).copied().unwrap_or(2).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Defs/Sounds/sounds.in2` 1.05 целиком (CRLF).
    const SOUNDS_IN2: &str = "[music]\r\nmenu = sounds/music/menu\r\nworld = sounds/music/world\r\nbattle = sounds/music/battle\r\n";
    const CHANNELS_INI: &str = "[number]\r\ninterface = 2\r\nwork = 2\r\nattacks = 4\r\narmy = 3\r\nfeedback = 2\r\nnature = 2\r\nvoice = 1\r\n";

    #[test]
    fn sounds_in2_is_text_ini_with_three_music_states() {
        let m = music_dirs(SOUNDS_IN2);
        assert_eq!(m.len(), 3);
        assert_eq!(m["menu"], "sounds/music/menu");
        assert_eq!(m["world"], "sounds/music/world");
        assert_eq!(m["battle"], "sounds/music/battle");
    }

    #[test]
    fn channels_ini_limits() {
        let c = channel_limits(CHANNELS_INI);
        assert_eq!(c.len(), 7);
        assert_eq!(c["voice"], 1);
        assert_eq!(c["attacks"], 4);
        assert_eq!(c["army"], 3);
    }

    #[test]
    fn flat_ini_comments_and_closing_tags() {
        let m = parse_flat_ini("; x\n[a]\nk = 1 ; c\n[/a]\n[b]\nk=2\n");
        assert_eq!(m["a"]["k"], "1");
        assert_eq!(m["b"]["k"], "2");
    }

    #[test]
    fn clip_ref_and_bank() {
        let r = ClipRef::parse("confirm/melee_sword:12").unwrap();
        assert_eq!(r.bank, "confirm/melee_sword");
        assert_eq!(r.index, 12);
        assert!(ClipRef::parse("nope").is_none());
        let b = BankDef {
            path: "x".into(),
            header: 3,
            clips: vec![[3, 2], [5, 4]],
        };
        let bytes = b"HDRabCDEF";
        assert_eq!(b.clip(bytes, 0).unwrap(), b"HDRab");
        assert_eq!(b.clip(bytes, 1).unwrap(), b"HDRCDEF");
        assert!(b.clip(bytes, 2).is_none());
        assert!(b.clip(b"HDRab", 1).is_none());
    }

    #[test]
    fn personality_cycles_over_shipped_voices() {
        let c = SoundCatalog {
            personalities: vec![1, 2, 3, 4],
            ..Default::default()
        };
        assert_eq!(c.personality(0), 1);
        assert_eq!(c.personality(5), 2);
        assert_eq!(SoundCatalog::default().personality(7), 1);
    }

    /// Настоящий `web/assets/data/sounds.json` и банки (`web/prepare_sound_assets.py`).
    mod real {
        use super::*;
        use std::path::{Path, PathBuf};

        fn asset(rel: &str) -> PathBuf {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("web/assets")
                .join(rel)
        }

        fn catalog() -> SoundCatalog {
            let b = std::fs::read(asset("data/sounds.json")).expect(
                "data/sounds.json — соберите: venv/bin/python -I web/prepare_sound_assets.py",
            );
            SoundCatalog::from_json(&b).expect("sounds.json")
        }

        fn all_refs(c: &SoundCatalog) -> Vec<String> {
            let mut v: Vec<String> = Vec::new();
            v.extend(
                c.confirm
                    .values()
                    .flat_map(|m| m.values().flatten().cloned()),
            );
            v.extend(
                c.knights
                    .values()
                    .flat_map(|r| r.values())
                    .flat_map(|m| m.values().flatten().cloned()),
            );
            v.extend(
                c.commentary
                    .values()
                    .flat_map(|m| m.values().flatten().cloned()),
            );
            v.extend(c.herald.values().flatten().cloned());
            v.extend(c.mentor.values().flatten().cloned());
            v.extend(
                c.bis
                    .values()
                    .flat_map(|s| s.parts.values())
                    .flat_map(|p| p.files.iter().cloned()),
            );
            v
        }

        #[test]
        fn catalog_matches_sounds_in2_and_files_exist() {
            let c = catalog();
            assert_eq!(c.sounds_in2["music"]["battle"], "sounds/music/battle");
            assert_eq!(c.tracks("menu").len(), 1);
            assert_eq!(c.tracks("world").len(), 9);
            assert_eq!(c.tracks("battle").len(), 8);
            assert_eq!(c.tracks("menu")[0].title, "Pride or Pain (Menu)");
            assert_eq!(c.limit("voice"), 1);
            for t in c.music.values().flatten() {
                assert!(asset(&t.path).is_file(), "{}", t.path);
            }
            for f in c.sfx.values().flatten() {
                assert!(asset(f).is_file(), "{f}");
            }
            for l in c.loops.values() {
                assert_eq!(l.files.len(), l.probs.len());
                assert!(l.times[0] <= l.times[1]);
            }
            // природа Q26: дождь и гром
            assert_eq!(c.sfx("nature/rain_loops").len(), 2);
            assert_eq!(c.sfx("nature/lightning").len(), 4);
            // отряды: голос из Units.txt, звуки из .unit
            assert_eq!(c.unit_voice["swordsman"], "Melee Sword");
            assert!(!c.unit_ack("swordsman", "ack_walk").is_empty());
            assert!(!c.unit_sfx("archer", "shoot").is_empty());
        }

        #[test]
        fn every_voice_clip_resolves_to_a_bank() {
            let c = catalog();
            let refs = all_refs(&c);
            assert!(refs.len() > 3000, "клипов {}", refs.len());
            for r in &refs {
                let cr = ClipRef::parse(r).unwrap_or_else(|| panic!("ссылка {r}"));
                let b = c
                    .banks
                    .get(&cr.bank)
                    .unwrap_or_else(|| panic!("банк {}", cr.bank));
                assert!(cr.index < b.clips.len(), "{r}");
            }
            for b in c.banks.values() {
                let len = std::fs::metadata(asset(&b.path)).expect(&b.path).len() as usize;
                let [off, n] = *b.clips.last().unwrap();
                assert_eq!(off + n, len, "{}: клипы до конца файла", b.path);
                assert_eq!(b.clips[0][0], b.header);
            }
            // голоса комментатора — те же личности, что у рыцарей
            let k: Vec<_> = c.knights.keys().collect();
            let m: Vec<_> = c.commentary.keys().collect();
            assert_eq!(k, m);
            assert_eq!(c.personalities.len(), k.len());
        }

        /// Клип, собранный из банка, декодирует тот же rodio/lewton, что и Bevy в игре (и в wasm).
        #[test]
        fn bank_clip_decodes_with_bevy_audio() {
            use bevy::audio::{AudioSource, Decodable, Source};
            let c = catalog();
            for (bank, idx) in [("herald", 0usize), ("bis", 3), ("confirm/melee_sword", 7)] {
                let b = &c.banks[bank];
                let bytes = std::fs::read(asset(&b.path)).unwrap();
                let clip = b.clip(&bytes, idx).unwrap();
                let src = AudioSource { bytes: clip.into() };
                let dec = src.decoder();
                assert_eq!(dec.sample_rate().get(), 22050, "{bank}");
                assert_eq!(dec.channels().get(), 1, "{bank}");
                let n = dec.count();
                assert!(n > 22050 / 4, "{bank}:{idx} — {n} сэмплов");
                let d = ogg_duration_secs(&src.bytes, 22050).unwrap();
                assert!((d - n as f32 / 22050.0).abs() < 0.05, "{bank}:{idx}: {d} с");
            }
        }
    }
}
