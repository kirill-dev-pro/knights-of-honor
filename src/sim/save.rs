//! Сохранение партии (Q4): весь [`SimWorld`] целиком в JSON — состояние ядра без таблиц (таблицы 1.05
//! грузятся заново, мир на них только ссылается индексами). Формат — `docs/ENGINE.md`, раздел
//! «Старт кампании и сохранения».
//!
//! ```text
//! { "meta":   { version, name, period, seed, player, player_key, difficulty, battle_pause, game_ms, ticks },
//!   "world":  SimWorld (serde),
//!   "extras": { "<подсистема>": … } }   // вид карты (game), планировщик событий и т. п.
//! ```
//!
//! Не сохраняется: очередь событий такта (`SimWorld::events` — её забирает UI). Ссылки `&'static str`
//! (семья культур, ключ провинции престола) пишутся строкой и при загрузке сводятся к тем же константам.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::tables::Difficulty;
use super::world::SimWorld;
use crate::data::world::Period;

/// Версия формата; загрузка другой версии — ошибка (миграций пока нет).
pub const SAVE_VERSION: u32 = 1;

/// Заголовок сохранения — для списка «Сохранённые игры» без разбора мира.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveMeta {
    pub version: u32,
    /// Название, которое ввёл игрок (или «Автосохранение»).
    pub name: String,
    pub period: Period,
    pub seed: u64,
    /// Индекс державы игрока в `SimWorld::kingdoms` и её ключ (для проверки при загрузке).
    pub player: Option<usize>,
    pub player_key: Option<String>,
    pub difficulty: Difficulty,
    /// «Боевая пауза» экрана выбора (битвы — Q15; пока только флаг партии).
    pub battle_pause: bool,
    pub game_ms: u64,
    pub ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveGame {
    pub meta: SaveMeta,
    pub world: SimWorld,
    /// Состояние вне ядра по подсистемам (вид карты, окна, планировщик событий…).
    #[serde(default)]
    pub extras: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug)]
pub enum SaveError {
    Json(serde_json::Error),
    Version(u32),
    /// Держава игрока в мире не та, что в заголовке.
    Player(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Json(e) => write!(f, "сохранение не читается: {e}"),
            SaveError::Version(v) => {
                write!(f, "сохранение версии {v}, ремейк читает {SAVE_VERSION}")
            }
            SaveError::Player(s) => write!(f, "сохранение повреждено: {s}"),
        }
    }
}

impl std::error::Error for SaveError {}

impl SaveGame {
    /// Снимок мира. `battle_pause` — флаг партии с экрана выбора.
    pub fn capture(world: &SimWorld, name: &str, battle_pause: bool) -> Self {
        let player_key = world.player.map(|p| world.kingdoms[p].key.clone());
        Self {
            meta: SaveMeta {
                version: SAVE_VERSION,
                name: name.to_owned(),
                period: world.period,
                seed: world.seed,
                player: world.player,
                player_key,
                difficulty: world.config.difficulty,
                battle_pause,
                game_ms: world.clock.game_ms,
                ticks: world.ticks_done,
            },
            world: world.clone(),
            extras: BTreeMap::new(),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("SaveGame сериализуется всегда")
    }

    pub fn from_json(s: &str) -> Result<Self, SaveError> {
        // сначала заголовок: другая версия — понятная ошибка, а не «нет поля» из глубины мира
        #[derive(Deserialize)]
        struct Head {
            meta: SaveMeta,
        }
        let head: Head = serde_json::from_str(s).map_err(SaveError::Json)?;
        if head.meta.version != SAVE_VERSION {
            return Err(SaveError::Version(head.meta.version));
        }
        let save: SaveGame = serde_json::from_str(s).map_err(SaveError::Json)?;
        let key = save.world.player.map(|p| {
            save.world
                .kingdoms
                .get(p)
                .map(|k| k.key.clone())
                .unwrap_or_default()
        });
        if key != save.meta.player_key {
            return Err(SaveError::Player(format!(
                "держава игрока {:?}, в заголовке {:?}",
                key, save.meta.player_key
            )));
        }
        Ok(save)
    }
}

/// `&'static str` под другим именем: serde считает поле `&str` заимствованным из входа (`'de: 'static`)
/// и не даёт читать из временной строки; псевдоним этого не видит, а `culture` возвращает константы.
pub type StaticStr = &'static str;

/// `Option<&'static str>` семьи культур: пишется строкой, читается через `culture_family` (семья
/// сводится сама к себе), так что ссылка снова указывает на константу таблицы.
pub(crate) mod culture {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<&'static str>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(c) => s.serialize_some(c),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<&'static str>, D::Error> {
        let raw: Option<String> = Option::deserialize(d)?;
        match raw {
            None => Ok(None),
            Some(c) => super::super::tables::culture_family(&c)
                .map(Some)
                .ok_or_else(|| serde::de::Error::custom(format!("неизвестная семья культур {c}"))),
        }
    }
}

/// Провинция престола православной церкви для `SimConfig` из сохранения (значение по умолчанию).
pub(crate) fn orthodox_hq() -> &'static str {
    super::economy::SimConfig::default().orthodox_hq_province
}
