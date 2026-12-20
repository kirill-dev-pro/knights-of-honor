//! Загрузка всех данных одним заходом: политкарта, таблицы JSON, раскладки окон, шрифты.
//! Через AssetServer (на вебе — `fetch` из `assets/`), разбор — чистыми функциями [`crate::data`].
//! Карта данных (что откуда) — `docs/ENGINE.md`, раздел «Данные Q3».

use std::collections::HashMap;

use bevy::asset::LoadState;
use bevy::prelude::*;

use super::assets::RawBytes;
use super::text::{FONT_KEYS, Fonts};
use crate::data::campaign::CampaignData;
use crate::data::declension::Declension;
use crate::data::politmap::{PoliticalMap, ProvinceId};
use crate::data::screens::WindowLayout;
use crate::data::world::{Period, PeriodSetup, WorldData, WorldSources};

/// `web/assets/data/*.json`.
pub const DATA_FILES: [&str; 9] = [
    "kingdoms_provinces",
    "names_en_ru",
    "buildings",
    "provinces",
    "heraldry",
    "kings",
    "ui_texts",
    "declension",
    "campaign",
];

/// `web/assets/ui/screens/*.in2` (копии `Defs/Screens/**` под короткими именами, см. prepare_assets.py).
pub const SCREEN_FILES: [&str; 12] = [
    "main_world",
    "top_toolbar",
    "province",
    "kingdom_info",
    "royal_family",
    "advantages",
    "ranking",
    "menu",
    "buildings",
    "court",
    "legend",
    "legend_religion",
];

/// Минимальная длина общей границы (рёбер пикселей) для сухопутных соседей.
const ADJ_MIN_EDGE: u32 = 3;

#[derive(Resource)]
pub struct Pending(Vec<(String, Handle<RawBytes>)>);

/// Разобранная политкарта (id провинции по пикселю) и соседство провинций.
#[derive(Resource)]
pub struct Politmap {
    pub map: PoliticalMap,
    pub adjacency: Vec<Vec<ProvinceId>>,
}

/// Стартовые данные мира и раскладки окон.
#[derive(Resource)]
pub struct GameData {
    pub world: WorldData,
    pub layouts: HashMap<String, WindowLayout>,
    /// Падежи названий для `<KINGDOM:gen>` и т. п.
    pub declension: Declension,
    /// Старт кампании (Q4): титулы, описания государств, строки меню, порог сложности.
    pub campaign: CampaignData,
}

impl GameData {
    pub fn layout(&self, key: &str) -> Option<&WindowLayout> {
        self.layouts.get(key)
    }

    /// RU-строка интерфейса по ссылке `таблица;ключ`; нет — сама ссылка (видно, чего не хватает).
    pub fn ru(&self, reference: &str) -> String {
        self.world
            .texts
            .ru(reference)
            .unwrap_or_else(|| reference.to_owned())
    }

    /// RU-строка с подстановкой `<KINGDOM:падеж>` (государство игрока) и `<REALM:падеж>`.
    pub fn ru_for(&self, reference: &str, kingdom: Option<&str>, realm: Option<&str>) -> String {
        self.declension.expand(&self.ru(reference), kingdom, realm)
    }
}

/// Партия: эпоха, за кого играем, что выбрано, режимы вида.
#[derive(Resource, Debug, Clone)]
pub struct Session {
    pub period: Period,
    /// Индекс государства игрока в [`PeriodSetup::kingdoms`].
    pub player: Option<usize>,
    pub selected: Option<ProvinceId>,
    /// Раскраска по владельцам (F10 переключает; стратегического вида пока нет).
    pub political: bool,
    /// Заглушка тумана войны (G): видны свои земли, вассалы, сюзерен и их соседи.
    pub fog: bool,
    /// Фильтр политического вида (цифровой блок).
    pub filter: PolitFilter,
}

/// Фильтры политического вида — кнопки `politmapbtnswnd.in2`, их сетка 3×3 повторяет цифровой блок:
/// 7 государства, 8 отношения, 9 дип. отношения / 4 религии, 5 риск мятежа, 6 товары /
/// 1 отряды, 2 постройки, 3 выход из политического вида.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PolitFilter {
    #[default]
    Vassals,
    Relation,
    Stance,
    Religion,
    RevoltRisk,
    Assets,
    Units,
    Buildings,
}

impl PolitFilter {
    /// Строка заголовка легенды (`politicallegend;*_title`).
    pub fn title_key(self) -> &'static str {
        match self {
            PolitFilter::Vassals => "politicallegend;vassals_title",
            PolitFilter::Relation => "politicallegend;relations_title",
            PolitFilter::Stance => "politicallegend;stance_title",
            PolitFilter::Religion => "politicallegend;religion_title",
            PolitFilter::RevoltRisk => "politicallegend;rebellion_title",
            PolitFilter::Assets => "politicallegend;assets_title",
            PolitFilter::Units => "politicallegend;units_title",
            PolitFilter::Buildings => "politicallegend;buildings_title",
        }
    }

    /// Задача очереди, которая даст данные для раскраски; `None` — фильтр уже работает.
    pub fn pending_task(self) -> Option<&'static str> {
        match self {
            PolitFilter::Vassals
            | PolitFilter::Religion
            | PolitFilter::Relation
            | PolitFilter::Stance => None,
            PolitFilter::RevoltRisk => Some("Q18"),
            PolitFilter::Assets => Some("Q7/Q8"),
            PolitFilter::Units => Some("Q14"),
            PolitFilter::Buildings => Some("Q6"),
        }
    }
}

impl Session {
    pub fn setup<'a>(&self, w: &'a WorldData) -> &'a PeriodSetup {
        w.period(self.period)
    }
}

/// Надпись «загрузка…»/ошибка шрифтом Bevy: растровые шрифты ещё не загружены.
#[derive(Component)]
pub struct LoadingLabel;

/// Стадия загрузки на заставке: атрибут `data-koh-stage` у `<html>`, подпись обновляет
/// `web/index.html`. На телефоне видно, на чём стоит старт (данные → карта → меню → готово).
pub fn stage(name: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = root.set_attribute("data-koh-stage", name);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = name;
}

pub fn start_loading(mut commands: Commands, assets: Res<AssetServer>) {
    stage("данные");
    let mut files: Vec<String> = vec!["maps/realms.bmp".into()];
    files.extend(DATA_FILES.iter().map(|f| format!("data/{f}.json")));
    files.extend(SCREEN_FILES.iter().map(|f| format!("ui/screens/{f}.in2")));
    files.extend(FONT_KEYS.iter().map(|f| format!("fonts/{f}.bft")));
    let handles = files
        .into_iter()
        .map(|f| {
            let h = assets.load(f.clone());
            (f, h)
        })
        .collect();
    commands.insert_resource(Pending(handles));
}

/// Ждёт все файлы, разбирает, кладёт ресурсы [`Politmap`], [`GameData`], [`Fonts`], [`Session`].
pub fn finish_loading(
    mut commands: Commands,
    pending: Option<Res<Pending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
    mut images: ResMut<Assets<Image>>,
    mut label: Single<(&mut Text2d, &mut Visibility), With<LoadingLabel>>,
) {
    let Some(pending) = pending else { return };
    for (name, h) in &pending.0 {
        if let Some(LoadState::Failed(err)) = assets.get_load_state(h) {
            error!("не загрузился {name}: {err}");
            label.0.0 = format!("Failed to load {name}: {err}");
            commands.remove_resource::<Pending>();
            return;
        }
    }
    let mut bytes: HashMap<&str, &[u8]> = HashMap::new();
    for (name, h) in &pending.0 {
        let Some(b) = raw.get(h) else { return };
        bytes.insert(name.as_str(), &b.0);
    }
    commands.remove_resource::<Pending>();
    match build(&bytes, &mut images) {
        Ok((pm, data, fonts)) => {
            stage("карта");
            info!(
                "политкарта {}×{}, провинций в таблице: {}",
                pm.map.width(),
                pm.map.height(),
                data.world.provinces.len()
            );
            let counts: Vec<String> = Period::ALL
                .iter()
                .map(|&p| {
                    let s = data.world.period(p);
                    format!("{} {}/{}", p.key(), s.kingdoms.len(), s.landed().count())
                })
                .collect();
            info!(
                "данные: государств (всего/с землёй) {}; окон {}, шрифтов {}",
                counts.join(", "),
                data.layouts.len(),
                fonts.0.len()
            );
            let period = Period::High;
            let player = data.world.period(period).default_player();
            commands.insert_resource(Session {
                period,
                player,
                selected: None,
                political: true,
                fog: false,
                filter: PolitFilter::default(),
            });
            commands.insert_resource(pm);
            commands.insert_resource(data);
            commands.insert_resource(fonts);
            *label.1 = Visibility::Hidden;
        }
        Err(e) => {
            error!("{e}");
            label.0.0 = e;
        }
    }
}

fn build(
    bytes: &HashMap<&str, &[u8]>,
    images: &mut Assets<Image>,
) -> Result<(Politmap, GameData, Fonts), String> {
    let get = |name: &str| -> Result<&[u8], String> {
        bytes
            .get(name)
            .copied()
            .ok_or_else(|| format!("нет {name}"))
    };
    let map =
        PoliticalMap::from_bmp(get("maps/realms.bmp")?).map_err(|e| format!("realms.bmp: {e}"))?;
    let adjacency = map.adjacency(ADJ_MIN_EDGE);
    let json = |n: &str| get(&format!("data/{n}.json"));
    let world = WorldData::from_sources(&WorldSources {
        kingdoms_provinces: json("kingdoms_provinces")?,
        names_en_ru: json("names_en_ru")?,
        buildings: json("buildings")?,
        provinces: json("provinces")?,
        heraldry: json("heraldry")?,
        kings: json("kings")?,
        ui_texts: json("ui_texts")?,
    })
    .map_err(|e| e.to_string())?;
    let mut layouts = HashMap::new();
    for s in SCREEN_FILES {
        let l = WindowLayout::from_bytes(get(&format!("ui/screens/{s}.in2"))?)
            .ok_or_else(|| format!("ui/screens/{s}.in2: нет [window]"))?;
        layouts.insert(s.to_owned(), l);
    }
    let font_bytes: Vec<(&'static str, &[u8])> = FONT_KEYS
        .iter()
        .map(|k| Ok((*k, get(&format!("fonts/{k}.bft"))?)))
        .collect::<Result<_, String>>()?;
    let fonts = Fonts::build(&font_bytes, images)?;
    Ok((
        Politmap { map, adjacency },
        GameData {
            world,
            layouts,
            declension: Declension::from_json(json("declension")?)?,
            campaign: CampaignData::from_json(json("campaign")?)?,
        },
        fonts,
    ))
}
