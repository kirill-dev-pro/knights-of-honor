//! Старт кампании (Q4): какие файлы королевских семей у каких государств, титулы правителей по
//! эпохам, описания государств для экрана выбора, метка сложности по числу провинций.
//!
//! ## Семьи: файл → государство
//!
//! Файлы `Maps/Europe/kings/<имя>;<эпоха>.txt` (`kings.json`, ключ — имя файла в нижнем регистре)
//! названы не всегда как государства `kingdoms_<эпоха>.ini`: 47/50/64 совпадений при 50/57/69 государствах.
//! Сопоставление — по содержанию файла (кто король) и по эпохе, в порядке:
//!
//! 1. точное имя той же эпохи ([`FamilySource::Exact`]);
//! 2. то же государство под другим написанием той же эпохи ([`FamilySource::Alias`], таблица [`ALIASES`]
//!    с доводом по содержанию);
//! 3. файл того же государства из соседней эпохи ([`FamilySource::OtherPeriod`], [`BORROWED`]) — в своей
//!    эпохе файла нет, а держава на карте есть;
//! 4. пробел ([`FamilySource::Gap`]) — только у безземельных: Damask и Syria (1000), Syria (1200).
//!
//! Итог 50/50, 55/57, 68/69; у всех государств с землёй (48/54/61) семья есть. Не взяты никем:
//! `scotland;800` (в 800 Шотландии нет — Highlands/Lothian со своими файлами), `anatolia;1200`,
//! `ireland;1200`.

use std::collections::HashMap;

use serde::Deserialize;

use super::world::{LocalName, Period, RoyalFamily};

/// Откуда у государства королевская семья.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FamilySource {
    /// Файл с тем же именем той же эпохи.
    Exact,
    /// Файл той же эпохи под другим именем (`muskovy` у Muscovy).
    Alias(&'static str),
    /// Файл того же государства из другой эпохи.
    OtherPeriod(Period, &'static str),
    /// Файла нет.
    #[default]
    Gap,
}

/// Другое написание той же эпохи: (эпоха или `*` — все, ключ государства в нижнем регистре, файл, довод).
pub const ALIASES: &[(&str, &str, &str, &str)] = &[
    ("*", "muscovy", "muskovy", "опечатка в имени файла; во всех эпохах файл Muskovy, государство Muscovy"),
    ("1000", "teuton order", "teuton knights", "Тевтонский орден: великий магистр Зибранд (1000)"),
    ("1200", "teuton order", "teuton knights", "Тевтонский орден: великий магистр Винрих фон Книпроде (1200)"),
    ("1000", "epir", "epirus", "Эпирский деспотат: деспот Михаил I Комнин Дука"),
    ("1000", "kiev", "ukraine", "Киевское княжество: князь Ростислав; государства Ukraine в 1000 нет"),
];

/// Файл соседней эпохи: (эпоха государства, ключ, эпоха файла, файл) — ближайшая эпоха, где у того же
/// государства файл есть.
pub const BORROWED: &[(&str, &str, Period, &str)] = &[
    ("800", "suzdal", Period::Late, "suzdal"),
    ("800", "ireland", Period::High, "ireland"),
    ("1000", "ryazan", Period::Early, "ryazan"),
    ("1200", "epirus", Period::High, "epirus"),
    ("1200", "latins", Period::High, "latins"),
];

/// Семья государства `key` эпохи `period` по файлам `kings.json` (`periods[эпоха][файл]`).
pub fn resolve_family(
    families: &HashMap<String, HashMap<String, RoyalFamily>>,
    period: Period,
    key: &str,
) -> (Option<RoyalFamily>, FamilySource) {
    let lc = key.to_ascii_lowercase();
    let get = |p: Period, file: &str| families.get(p.key()).and_then(|f| f.get(file)).cloned();
    if let Some(f) = get(period, &lc) {
        return (Some(f), FamilySource::Exact);
    }
    for &(p, k, file, _) in ALIASES {
        if (p == "*" || p == period.key())
            && k == lc
            && let Some(f) = get(period, file)
        {
            return (Some(f), FamilySource::Alias(file));
        }
    }
    for &(p, k, from, file) in BORROWED {
        if p == period.key()
            && k == lc
            && let Some(f) = get(from, file)
        {
            return (Some(f), FamilySource::OtherPeriod(from, file));
        }
    }
    (None, FamilySource::Gap)
}

/// Титулы государства в эпохе (`kingdoms_<эпоха>.ini`: `title`, `king_title`, `queen_title`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct KingdomTitles {
    pub title: String,
    pub king_title: String,
    pub queen_title: String,
    #[serde(default)]
    pub title_ru: Option<String>,
    #[serde(default)]
    pub king_title_ru: Option<String>,
    #[serde(default)]
    pub queen_title_ru: Option<String>,
}

/// Метка сложности государства на экране выбора — по числу провинций на старте
/// (`Maps/Europe/map/diff_levels.ini`: `normal = 3,4`; меньше — трудно, больше — легко).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StartDifficulty {
    Easy,
    Normal,
    Hard,
}

impl StartDifficulty {
    /// Строка RU (`start_europe;tab_*`: «Низкая», «Средняя», «Высокая»).
    pub fn text_key(self) -> &'static str {
        match self {
            StartDifficulty::Easy => "start_europe;tab_easy",
            StartDifficulty::Normal => "start_europe;tab_normal",
            StartDifficulty::Hard => "start_europe;tab_hard",
        }
    }
}

/// `web/assets/data/campaign.json` (`web/prepare_start_assets.py`).
#[derive(Debug, Clone, Default)]
pub struct CampaignData {
    /// Границы «нормальной» сложности по числу провинций, включительно.
    pub difficulty_normal: [usize; 2],
    titles: HashMap<String, HashMap<String, KingdomTitles>>,
    descriptions: HashMap<String, String>,
    strings: HashMap<String, String>,
}

#[derive(Deserialize)]
struct RawCampaign {
    difficulty_normal: Vec<usize>,
    titles: HashMap<String, HashMap<String, KingdomTitles>>,
    descriptions: HashMap<String, String>,
    strings: HashMap<String, String>,
}

impl CampaignData {
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let raw: RawCampaign =
            serde_json::from_slice(bytes).map_err(|e| format!("campaign.json: {e}"))?;
        let [lo, hi] = raw.difficulty_normal[..] else {
            return Err("campaign.json: difficulty_normal — не пара".into());
        };
        Ok(Self {
            difficulty_normal: [lo, hi],
            titles: raw.titles,
            descriptions: raw.descriptions,
            strings: raw.strings,
        })
    }

    pub fn titles(&self, period: Period, key: &str) -> Option<&KingdomTitles> {
        self.titles
            .get(period.key())?
            .get(&key.to_ascii_lowercase())
    }

    /// Титул правителя по-русски («король», «князь», «султан»…), по умолчанию «король».
    pub fn king_title_ru(&self, period: Period, key: &str) -> Option<&str> {
        self.titles(period, key)?.king_title_ru.as_deref()
    }

    /// Описание государства (`eu_kingdomdescr.txt`, буквица снята).
    pub fn description(&self, key: &str) -> Option<&str> {
        self.descriptions
            .get(&key.to_ascii_lowercase())
            .map(String::as_str)
    }

    /// Строка меню `таблица;ключ` (mainwnd, singlewnd, prefs, save_dlg, load_dlg).
    pub fn ru(&self, reference: &str) -> Option<&str> {
        self.strings.get(reference).map(String::as_str)
    }

    pub fn difficulty(&self, provinces: usize) -> StartDifficulty {
        let [lo, hi] = self.difficulty_normal;
        if provinces < lo {
            StartDifficulty::Hard
        } else if provinces > hi {
            StartDifficulty::Easy
        } else {
            StartDifficulty::Normal
        }
    }
}

/// Государства, за которые можно начать: с землёй, кроме Папства (в оригинале его нет в списке —
/// кадр VM 19: 53 строки при 54 государствах с землёй). Порядок — по RU-имени, как в списке оригинала.
pub fn playable(setup: &super::world::PeriodSetup) -> Vec<usize> {
    let mut v: Vec<usize> = (0..setup.kingdoms.len())
        .filter(|&i| {
            let k = &setup.kingdoms[i];
            !k.provinces.is_empty() && !k.key.eq_ignore_ascii_case("papacy")
        })
        .collect();
    v.sort_by(|&a, &b| ru_order(&setup.kingdoms[a].name).cmp(&ru_order(&setup.kingdoms[b].name)));
    v
}

/// Ключ сортировки RU-имени: «ё» как «е», регистр не важен.
fn ru_order(n: &LocalName) -> String {
    n.ru.to_lowercase().replace('ё', "е")
}
