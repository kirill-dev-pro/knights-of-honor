//! `web/assets/data/strat.json` — описание ассетов стратегической карты (собирает `web/prepare_assets.py`):
//! текстуры земли, атлас объектов (деревья, горы, пятна, тайлы дорог/рек/берегов), города, зоны,
//! армия, флаги, облака и расстановка объектов/зон из `Maps/Europe/map/*.ini`.
//!
//! Координаты — мировые px (0…28 672); `origin` — точка привязки в картинке, `rect` — `[x, y, w, h]` в атласе.

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct TerrainTex {
    pub file: String,
    /// Размер кадра.
    pub size: [u32; 2],
    /// Кадров анимации (вода — 30, столбиком).
    #[serde(default = "one")]
    pub frames: u32,
    pub name: String,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize)]
pub struct AtlasSprite {
    pub origin: [i32; 2],
    pub rect: [u32; 4],
    /// Лист кадров (деревья: 5 × 3).
    #[serde(default = "one")]
    pub cols: u32,
    #[serde(default = "one")]
    pub rows: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TownSprite {
    pub origin: [i32; 2],
    pub rect: [u32; 4],
    /// Флаги на башнях: `[dx, dy, тип]` относительно точки замка.
    pub flags: Vec<[i32; 3]>,
    /// Смещение подписи (`title_offs`).
    pub title: [i32; 2],
}

#[derive(Debug, Clone, Deserialize)]
pub struct ZoneSprite {
    pub origin: [i32; 2],
    /// `title_offs` — середина ряда значков над зоной.
    #[serde(default)]
    pub title: [i32; 2],
    pub rect: [u32; 4],
}

#[derive(Debug, Clone, Deserialize)]
pub struct ArmySheet {
    pub file: String,
    /// Карта веса перекраски W (R = G = B = W).
    pub w: String,
    pub frame: [u32; 2],
    pub dirs: u32,
    pub walk_rows: u32,
    pub idle_rows: u32,
    pub origin: [i32; 2],
}

#[derive(Debug, Clone, Deserialize)]
pub struct FlagRow {
    /// Верх строки в листе.
    pub y: u32,
    pub frame: [u32; 2],
    pub frames: u32,
    /// Столбцов: 0 — полотнище (`*main`), 1… — фигуры (`ornament`).
    pub count: u32,
    pub origin: [i32; 2],
}

#[derive(Debug, Clone, Deserialize)]
pub struct FlagSheet {
    pub file: String,
    pub w: String,
    pub army: FlagRow,
    pub castle: FlagRow,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CloudSprite {
    pub origin: [i32; 2],
    pub offset: [i32; 2],
    pub rect: [u32; 4],
}

/// Стартовое развитие эпохи (`devlevels.ini`, вариант `.1`), проценты.
#[derive(Debug, Clone, Deserialize)]
pub struct DevLevels {
    pub villages: u32,
    /// Доли зон уровней 1, 2, 3.
    pub zone_levels: Vec<u32>,
    /// Доли замков четырёх размеров.
    pub castle_levels: Vec<u32>,
    pub castle_wall: u32,
    pub castle_buildings: u32,
    pub castle_towers: u32,
}

/// Зона на карте (`zones.ini`): тип, мировые px, провинция.
#[derive(Debug, Clone, Deserialize)]
pub struct ZoneSite(pub String, pub i32, pub i32, pub u8);

#[derive(Debug, Clone, Deserialize)]
pub struct StratDefs {
    pub terrain: BTreeMap<String, TerrainTex>,
    pub tree_types: BTreeMap<String, String>,
    pub objects_atlas: String,
    pub sprites: BTreeMap<String, AtlasSprite>,
    /// Имена объектов по номерам в [`StratDefs::objects`] (ключи `sprites`).
    pub object_names: Vec<String>,
    /// `[номер имени, x, y, пятно]`: пятна (`grpat.ini`) лежат на земле под деревьями, объекты (`grobj.ini`:
    /// горы, озёра, водопады) — над ними.
    pub objects: Vec<[i32; 4]>,
    pub towns_atlas: String,
    pub towns: BTreeMap<String, TownSprite>,
    pub zones_atlas: String,
    pub zones: BTreeMap<String, ZoneSprite>,
    pub zone_list: Vec<ZoneSite>,
    pub army: ArmySheet,
    pub flags: FlagSheet,
    pub clouds_atlas: String,
    pub clouds: BTreeMap<String, CloudSprite>,
    /// Ключ — год эпохи (`800`, `1000`, `1200`).
    pub devlevels: BTreeMap<String, DevLevels>,
}

impl StratDefs {
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| format!("strat.json: {e}"))
    }

    /// Номера текстур земли (`idx`) по возрастанию.
    pub fn terrain_indices(&self) -> Vec<u8> {
        let mut v: Vec<u8> = self.terrain.keys().filter_map(|k| k.parse().ok()).collect();
        v.sort_unstable();
        v
    }

    pub fn tree_sprite(&self, kind: u8, variant: u8) -> Option<&AtlasSprite> {
        self.sprites.get(&format!("tree_{kind}_{variant}"))
    }

    /// Спрайт города: культура (1 — католики, 2 — православные, 3 — мусульмане), уровень 0…11.
    pub fn town(&self, culture: u8, level: u8) -> Option<&TownSprite> {
        self.towns.get(&format!("castle_{culture}_{level}"))
    }

    /// Спрайт зоны: `euro`/`arab`/`pagan`, тип из `zones.ini`, уровень 0…2 (есть не у всех — берём
    /// ближайший ниже), целая или разорённая.
    pub fn zone(
        &self,
        culture: &str,
        kind: &str,
        level: u8,
        ruined: bool,
    ) -> Option<(&str, &ZoneSprite)> {
        // разорённого вида нет у ферм 3-го типа
        let states: &[&str] = if ruined { &["d", ""] } else { &[""] };
        for d in states {
            for c in [culture, "euro"] {
                for lv in (0..=level).rev() {
                    if let Some((k, z)) = self.zones.get_key_value(&format!("{c}_{kind}_{d}{lv}")) {
                        return Some((k.as_str(), z));
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "terrain": {"0": {"file": "strat/terrain/t0.png", "size": [320, 180], "name": "Grass 1.bmp"},
                  "87": {"file": "strat/terrain/t87.png", "size": [192, 114], "frames": 30, "name": "water deep.bmp"}},
      "tree_types": {"1": "decid"},
      "objects_atlas": "strat/objects.png",
      "sprites": {"tree_1_0": {"origin": [25, 35], "cols": 5, "rows": 3, "rect": [0, 0, 300, 180]},
                  "obj_wmount7": {"origin": [90, 120], "rect": [304, 0, 180, 140]}},
      "object_names": ["obj_wmount7"],
      "objects": [[0, 100, 200, 0]],
      "towns_atlas": "strat/towns.png",
      "towns": {"castle_1_0": {"origin": [129, 77], "flags": [[-40, -30, 1]], "title": [-5, -115], "rect": [0, 0, 274, 192]}},
      "zones_atlas": "strat/zones.png",
      "zones": {"euro_farm_zone_0": {"origin": [44, 48], "rect": [0, 0, 103, 83]},
                "euro_farm_zone_1": {"origin": [44, 48], "rect": [0, 0, 103, 83]}},
      "zone_list": [["farm_zone", 14508, 652, 3]],
      "army": {"file": "strat/army.png", "w": "strat/army_w.png", "frame": [73, 73], "dirs": 8,
               "walk_rows": 14, "idle_rows": 7, "origin": [36, 43]},
      "flags": {"file": "strat/flags.png", "w": "strat/flags_w.png",
                "army": {"y": 0, "frame": [18, 54], "frames": 15, "count": 32, "origin": [9, 61]},
                "castle": {"y": 810, "frame": [34, 29], "frames": 15, "count": 32, "origin": [30, 26]}},
      "clouds_atlas": "strat/clouds.png",
      "clouds": {"cloud1_cloud": {"origin": [190, 98], "offset": [31, -161], "rect": [496, 0, 380, 196]}},
      "devlevels": {"1000": {"villages": 55, "zone_levels": [50, 40, 10], "castle_levels": [30, 40, 20, 10],
                             "castle_wall": 30, "castle_buildings": 20, "castle_towers": 20}},
      "_extra": "лишние поля не мешают"
    }"#;

    #[test]
    fn parses_and_looks_up() {
        let d = StratDefs::from_json(SAMPLE.as_bytes()).unwrap();
        assert_eq!(d.terrain_indices(), vec![0, 87]);
        assert_eq!(d.terrain["87"].frames, 30);
        assert_eq!(d.terrain["0"].frames, 1);
        assert_eq!(d.tree_sprite(1, 0).unwrap().cols, 5);
        assert_eq!(d.town(1, 0).unwrap().flags[0], [-40, -30, 1]);
        // уровня 2 у фермы нет — берётся 1; арабской нет — европейская
        assert_eq!(
            d.zone("arab", "farm_zone", 2, false).unwrap().0,
            "euro_farm_zone_1"
        );
        assert!(d.zone("euro", "harbor_zone", 0, false).is_none());
        assert_eq!(d.zone_list[0].3, 3);
        assert_eq!(d.devlevels["1000"].castle_levels, vec![30, 40, 20, 10]);
    }
}
