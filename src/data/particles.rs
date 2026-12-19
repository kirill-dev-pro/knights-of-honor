//! Атмосфера (Q26): `data/particles.json` и `data/movies.json` (собирает `web/prepare_atmosphere_assets.py`).
//!
//! `Defs/Misc/particles.in2` — текстовый INI, а не бинарь: `[images]` 0…5 — частицы в воздухе (капли трёх
//! размеров `Images/Air/wdrops_*.bmp`, снежинки `snow1/2.bmp`), `[drop_images]` 0…3 — всплески на земле
//! (`plok_z_*`) и на воде (`plok_w_*`). Каждый пункт — дескриптор `.img` (`CDrawSourceImageDef`): лист,
//! `cols × rows`, `drawmode = translu` с `drawmodepercent`. У капель столбец листа — наклон струи
//! (dx/dy ≈ −0,7, −0,33, 0, 0,33, 0,7), строка — вариант. Рядом — дальний туман `images/wv_fog.rle`,
//! пена прибоя `worldwaves.img` (32 направления × 29 кадров) и маска блика солнца `sunshine_way.msk.world`.

use serde::Deserialize;

/// Лист частиц (`.img` → PNG с альфой).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ParticleSheet {
    pub slot: u32,
    pub name: String,
    /// `rain` / `snow` у частиц в воздухе; у всплесков нет.
    #[serde(default)]
    pub kind: String,
    /// Всплеск на воде (`*_water`).
    #[serde(default)]
    pub on_water: bool,
    pub file: String,
    pub size: [u32; 2],
    pub cols: u32,
    pub rows: u32,
    pub frame: [u32; 2],
    /// `drawmodepercent` при `drawmode = translu`, иначе 100.
    pub opacity_pct: u32,
}

impl ParticleSheet {
    pub fn is_snow(&self) -> bool {
        self.kind == "snow"
    }

    /// Прямоугольник кадра `[x, y, w, h]` (столбец, строка).
    pub fn frame_rect(&self, col: u32, row: u32) -> [u32; 4] {
        let [w, h] = self.frame;
        [(col % self.cols) * w, (row % self.rows) * h, w, h]
    }

    pub fn opacity(&self) -> f32 {
        self.opacity_pct as f32 / 100.0
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FogDef {
    pub file: String,
    pub size: [u32; 2],
}

/// Пена прибоя: столбец — направление (0 — к зрителю, по часовой, как у армий), строка — кадр.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FoamDef {
    pub file: String,
    pub size: [u32; 2],
    pub cols: u32,
    pub rows: u32,
    pub frame: [u32; 2],
    pub origin: [i32; 2],
    pub animtime_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SunshineDef {
    pub file: String,
    pub size: [u32; 2],
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ParticleDefs {
    pub images: Vec<ParticleSheet>,
    pub drop_images: Vec<ParticleSheet>,
    pub fog: FogDef,
    pub foam: FoamDef,
    pub sunshine: SunshineDef,
    /// Переключатели «Графики» окна настроек (`prefs.in2`).
    pub prefs: Vec<String>,
}

impl ParticleDefs {
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let d: Self = serde_json::from_slice(bytes).map_err(|e| format!("particles.json: {e}"))?;
        if d.images.is_empty() || d.drop_images.is_empty() {
            return Err("particles.json: нет частиц".into());
        }
        for s in d.images.iter().chain(&d.drop_images) {
            if s.cols == 0
                || s.rows == 0
                || s.frame[0] * s.cols != s.size[0]
                || s.frame[1] * s.rows != s.size[1]
            {
                return Err(format!(
                    "particles.json: лист {} не делится на кадры",
                    s.name
                ));
            }
        }
        Ok(d)
    }

    /// Частицы в воздухе: снег или дождь.
    pub fn air(&self, snow: bool) -> impl Iterator<Item = &ParticleSheet> {
        self.images.iter().filter(move |s| s.is_snow() == snow)
    }

    /// Всплески: на воде или на земле.
    pub fn splashes(&self, water: bool) -> impl Iterator<Item = &ParticleSheet> {
        self.drop_images.iter().filter(move |s| s.on_water == water)
    }

    /// Все картинки, которые нужно загрузить.
    pub fn files(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self
            .images
            .iter()
            .chain(&self.drop_images)
            .map(|s| s.file.as_str())
            .collect();
        v.extend([
            self.fog.file.as_str(),
            self.foam.file.as_str(),
            self.sunshine.file.as_str(),
        ]);
        v.sort_unstable();
        v.dedup();
        v
    }
}

/// Ролик (`.bik` → `.webm`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Movie {
    pub name: String,
    pub source: String,
    pub file: String,
    pub size: [u32; 2],
    pub secs: f32,
    pub audio: bool,
}

/// `data/movies.json`: ролики по порядку показа и заставка загрузки.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Movies {
    pub title: String,
    pub title_size: [u32; 2],
    pub movies: Vec<Movie>,
}

impl Movies {
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| format!("movies.json: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn assets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("web/assets")
    }

    fn defs() -> ParticleDefs {
        ParticleDefs::from_json(&std::fs::read(assets().join("data/particles.json")).unwrap())
            .unwrap()
    }

    /// PNG: ширина и высота из заголовка IHDR.
    fn png_size(path: &Path) -> [u32; 2] {
        let b = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(&b[1..4], b"PNG", "{}", path.display());
        let be = |o: usize| u32::from_be_bytes(b[o..o + 4].try_into().unwrap());
        [be(16), be(20)]
    }

    #[test]
    fn particles_in2_decoded_as_in_the_original() {
        let d = defs();
        // [images] 0…5: три размера капель, снежинки 1 и 2 (снежинка 2 записана дважды — вес)
        let names: Vec<&str> = d.images.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "rain_big", "rain_med", "rain_sma", "snow1", "snow2", "snow2"
            ]
        );
        assert_eq!(d.air(false).count(), 3);
        assert_eq!(d.air(true).count(), 3);
        // [drop_images] 0…3: всплески на земле и на воде
        let drops: Vec<(&str, bool)> = d
            .drop_images
            .iter()
            .map(|s| (s.name.as_str(), s.on_water))
            .collect();
        assert_eq!(
            drops,
            [
                ("rain1", false),
                ("rain2", false),
                ("rain1_water", true),
                ("rain2_water", true)
            ]
        );
        // капли: лист 5 наклонов × 4 варианта, полупрозрачные 33 %; снег непрозрачный
        let big = &d.images[0];
        assert_eq!((big.cols, big.rows, big.frame), (5, 4, [9, 14]));
        assert_eq!(big.opacity_pct, 33);
        assert_eq!(big.frame_rect(3, 1), [27, 14, 9, 14]);
        assert_eq!(d.images[3].frame, [2, 2]);
        assert_eq!(d.images[3].opacity_pct, 100);
        // всплеск — столбик из 5 кадров; на воде крупный ярче (50 %)
        let w = &d.drop_images[2];
        assert_eq!(
            (w.cols, w.rows, w.frame, w.opacity_pct),
            (1, 5, [16, 10], 50)
        );
        assert_eq!(d.drop_images[0].frame, [12, 8]);
    }

    #[test]
    fn fog_foam_and_sunshine_match_their_files() {
        let d = defs();
        assert_eq!(d.fog.size, [1024, 219]);
        assert_eq!(d.foam.cols, 32);
        assert_eq!(d.foam.rows, 29);
        assert_eq!(d.foam.frame, [50, 30]);
        assert_eq!(d.foam.origin, [24, 14]);
        assert_eq!(d.foam.animtime_ms, 100);
        assert_eq!(d.sunshine.size, [1152, 1088]);
        assert_eq!(
            d.prefs,
            [
                "distant_fog",
                "clouds_rain",
                "sea_waves",
                "water_anim",
                "water_light",
                "cl_shades"
            ]
        );
        for s in d.images.iter().chain(&d.drop_images) {
            assert_eq!(png_size(&assets().join(&s.file)), s.size, "{}", s.name);
        }
        assert_eq!(png_size(&assets().join(&d.fog.file)), d.fog.size);
        assert_eq!(png_size(&assets().join(&d.foam.file)), d.foam.size);
        assert_eq!(png_size(&assets().join(&d.sunshine.file)), d.sunshine.size);
        assert_eq!(d.files().len(), 12);
    }

    #[test]
    fn movies_converted_in_play_order() {
        let m =
            Movies::from_json(&std::fs::read(assets().join("data/movies.json")).unwrap()).unwrap();
        let names: Vec<&str> = m.movies.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["sf", "ea", "intro", "bss"]);
        let intro = &m.movies[2];
        assert_eq!(intro.size, [1024, 576]);
        assert!(intro.audio && intro.secs > 140.0);
        assert!(!m.movies[0].audio && !m.movies[1].audio);
        for x in &m.movies {
            let b = std::fs::read(assets().join(&x.file)).unwrap();
            // WebM = EBML: 1A 45 DF A3, тип документа «webm»
            assert_eq!(&b[..4], &[0x1a, 0x45, 0xdf, 0xa3], "{}", x.file);
            assert!(b[..64].windows(4).any(|w| w == b"webm"), "{}", x.file);
        }
        assert_eq!(m.title_size, [1024, 768]);
        assert!(assets().join(&m.title).exists());
    }

    #[test]
    fn bad_sheet_is_rejected() {
        let mut j: serde_json::Value =
            serde_json::from_slice(&std::fs::read(assets().join("data/particles.json")).unwrap())
                .unwrap();
        j["images"][0]["cols"] = 4.into();
        assert!(ParticleDefs::from_json(j.to_string().as_bytes()).is_err());
    }
}
