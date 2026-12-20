//! Атмосфера стратегической карты (Q26) — чистая логика без ECS: погода, туман, направление прибоя.
//!
//! * **Погода** меняется по «эпохам» игрового времени ([`WEATHER_EPOCH_MS`]); бросок — поток
//!   [`Stream::Atmosphere`] от сида кампании и номера эпохи, так что в одной партии погода повторяется.
//!   Регион — климат провинции в центре вида (`realms_climate.ini`): в снежном вместо дождя снег,
//!   в пустыне осадков нет. Времён года в оригинале нет (ни в данных, ни в источниках) — их нет и здесь.
//! * **Дальний туман** — полоса `images/wv_fog.rle` (1024×219, белая, альфа ≈ 48 % сверху → 0) по верху
//!   экрана карты: вид сверху под углом, верх экрана — даль.
//! * **Прибой** — лист `worldfoam` 32 направления: столбец 0 — волна к зрителю (юг), дальше по часовой
//!   на экране (как армии, [`super::strat::dir8`]); волна катится от воды к суше.

use bevy::math::Vec2;

use crate::sim::army::Weather;
use crate::sim::rng::{SimRng, Stream};

/// Длина эпохи погоды, мс игрового времени (2 игровые минуты; в данных оригинала не нашлось — подобрано).
pub const WEATHER_EPOCH_MS: u64 = 120_000;

/// Шансы погоды на эпоху, % (подобраны; бои Q16 берут дождь 15 %, снег в горах 10 %).
pub const RAIN_PCT: u64 = 20;
pub const SNOW_PCT: u64 = 35;
pub const FOG_PCT: u64 = 10;
pub const DESERT_FOG_PCT: u64 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MapWeather {
    #[default]
    Clear,
    Rain,
    Snow,
    Fog,
}

impl MapWeather {
    pub const ALL: [MapWeather; 4] = [Self::Clear, Self::Rain, Self::Snow, Self::Fog];

    /// Следующая в цикле отладочной клавиши Shift+W: ясно → дождь → снег → туман → ясно.
    pub fn next(self) -> Self {
        match self {
            Self::Clear => Self::Rain,
            Self::Rain => Self::Snow,
            Self::Snow => Self::Fog,
            Self::Fog => Self::Clear,
        }
    }

    pub fn ru(self) -> &'static str {
        match self {
            Self::Clear => "ясно",
            Self::Rain => "дождь",
            Self::Snow => "снег",
            Self::Fog => "туман",
        }
    }

    pub fn precipitation(self) -> bool {
        matches!(self, Self::Rain | Self::Snow)
    }

    /// Насколько пасмурно: затемнение земли и облаков (0 — солнце).
    pub fn overcast(self) -> f32 {
        match self {
            Self::Clear => 0.0,
            Self::Rain => 1.0,
            Self::Snow => 0.6,
            Self::Fog => 0.45,
        }
    }
}

/// Номер эпохи погоды по игровому времени.
pub fn weather_epoch(game_ms: u64) -> u64 {
    game_ms / WEATHER_EPOCH_MS
}

/// Погода эпохи для климата провинции (`snow`, `desert`, `palms` или `None` — умеренный).
pub fn roll_weather(seed: u64, epoch: u64, climate: Option<&str>) -> MapWeather {
    let r = SimRng::stream(seed, Stream::Atmosphere, epoch).below(100);
    match climate {
        Some("snow") if r < SNOW_PCT => MapWeather::Snow,
        Some("snow") if r < SNOW_PCT + FOG_PCT => MapWeather::Fog,
        Some("desert") if r < DESERT_FOG_PCT => MapWeather::Fog,
        Some("desert") | Some("snow") => MapWeather::Clear,
        _ if r < RAIN_PCT => MapWeather::Rain,
        _ if r < RAIN_PCT + FOG_PCT => MapWeather::Fog,
        _ => MapWeather::Clear,
    }
}

/// Непрозрачность полосы дальнего тумана: полная на обычных зумах, к самому мелкому (вся Европа, 1/8)
/// гаснет до половины; в тумане — гуще.
pub fn fog_strength(zoom: f32, weather: MapWeather) -> f32 {
    let base = 0.5 + 0.5 * ((zoom - 0.125) / (0.5 - 0.125)).clamp(0.0, 1.0);
    match weather {
        MapWeather::Fog => (base * 1.9).min(1.9),
        MapWeather::Rain | MapWeather::Snow => base * 1.3,
        MapWeather::Clear => base,
    }
}

/// Пелена на весь экран (туман, ливень), 0…1.
pub fn haze(weather: MapWeather) -> f32 {
    match weather {
        MapWeather::Fog => 0.28,
        MapWeather::Rain => 0.10,
        MapWeather::Snow => 0.08,
        MapWeather::Clear => 0.0,
    }
}

/// Частиц в воздухе на экран 1024×768.
pub fn particle_count(weather: MapWeather) -> usize {
    match weather {
        MapWeather::Rain => 420,
        MapWeather::Snow => 260,
        _ => 0,
    }
}

/// Погода над полем боя (Q16, `Battle.weather`) на языке погоды карты: те же листы `particles.in2`,
/// пасмурность и пелена, что над стратегической картой.
pub fn battle_weather(w: Weather) -> MapWeather {
    match w {
        Weather::Clear => MapWeather::Clear,
        Weather::Rain => MapWeather::Rain,
        Weather::Snow => MapWeather::Snow,
    }
}

/// Частиц над полем боя высотой `field_h` px: та же плотность, что на экране карты 1024×768.
pub fn field_particle_count(weather: MapWeather, field_h: f32) -> usize {
    (particle_count(weather) as f32 * field_h / crate::view::BASE_H).round() as usize
}

/// Столбец листа капель (наклоны −0,7, −0,33, 0, 0,33, 0,7) для отношения ветра vx/vy.
pub fn rain_column(slope: f32) -> u32 {
    ((slope / 0.33).round() as i32 + 2).clamp(0, 4) as u32
}

/// Столбец листа пены для направления волны `v` в страт-px (y вниз): 0 — на юг, по часовой (32 шага).
pub fn foam_dir(v: Vec2) -> Option<u8> {
    if v.length_squared() < 1e-6 {
        return None;
    }
    let a = (-v.x).atan2(v.y);
    let step = std::f32::consts::TAU / 32.0;
    Some(((a / step).round() as i32).rem_euclid(32) as u8)
}

/// Единичный вектор направления столбца пены (обратное к [`foam_dir`]).
pub fn foam_vec(dir: u8) -> Vec2 {
    let a = dir as f32 * std::f32::consts::TAU / 32.0;
    Vec2::new(-a.sin(), a.cos())
}

/// Прибой по окну вершин N×N (`water[y][x]` — вершина под водой): волна идёт от середины воды к середине
/// суши (в страт-px, y сжат на 9/16). `None` — нет ни воды, ни суши.
pub fn shore_wave<const N: usize>(water: &[[bool; N]; N]) -> Option<u8> {
    let (mut w, mut l) = ((Vec2::ZERO, 0.0f32), (Vec2::ZERO, 0.0f32));
    for (y, row) in water.iter().enumerate() {
        for (x, &is_water) in row.iter().enumerate() {
            let p = Vec2::new(x as f32, y as f32 * 9.0 / 16.0);
            let acc = if is_water { &mut w } else { &mut l };
            acc.0 += p;
            acc.1 += 1.0;
        }
    }
    if w.1 == 0.0 || l.1 == 0.0 {
        return None;
    }
    foam_dir(l.0 / l.1 - w.0 / w.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battle_weather_uses_map_sheets_on_field_area() {
        assert_eq!(battle_weather(Weather::Clear), MapWeather::Clear);
        assert_eq!(battle_weather(Weather::Rain), MapWeather::Rain);
        assert_eq!(battle_weather(Weather::Snow), MapWeather::Snow);
        // поле 1024×576 — три четверти экрана карты
        assert_eq!(field_particle_count(MapWeather::Rain, 576.0), 315);
        assert_eq!(field_particle_count(MapWeather::Snow, 576.0), 195);
        assert_eq!(field_particle_count(MapWeather::Clear, 576.0), 0);
        assert_eq!(
            field_particle_count(MapWeather::Rain, crate::view::BASE_H),
            particle_count(MapWeather::Rain)
        );
    }

    #[test]
    fn weather_cycle_covers_all() {
        let mut w = MapWeather::Clear;
        let mut seen = vec![];
        for _ in 0..4 {
            seen.push(w);
            w = w.next();
        }
        assert_eq!(w, MapWeather::Clear);
        assert_eq!(seen, MapWeather::ALL);
        assert_eq!(MapWeather::Snow.ru(), "снег");
    }

    #[test]
    fn weather_roll_is_deterministic_and_follows_climate() {
        assert_eq!(weather_epoch(119_999), 0);
        assert_eq!(weather_epoch(120_000), 1);
        let seed = 0x5eed;
        for e in 0..50 {
            assert_eq!(roll_weather(seed, e, None), roll_weather(seed, e, None));
        }
        let count = |climate: Option<&str>, w: MapWeather| {
            (0..2000)
                .filter(|&e| roll_weather(seed, e, climate) == w)
                .count()
        };
        // умеренный климат: дождь ≈ 20 %, снега нет
        let rain = count(None, MapWeather::Rain);
        assert!((300..500).contains(&rain), "{rain}");
        assert_eq!(count(None, MapWeather::Snow), 0);
        // снежный: снег ≈ 35 %, дождя нет
        let snow = count(Some("snow"), MapWeather::Snow);
        assert!((600..800).contains(&snow), "{snow}");
        assert_eq!(count(Some("snow"), MapWeather::Rain), 0);
        // пустыня: только редкий туман
        assert_eq!(count(Some("desert"), MapWeather::Rain), 0);
        assert_eq!(count(Some("desert"), MapWeather::Snow), 0);
        assert!(count(Some("desert"), MapWeather::Fog) < 200);
        // пальмы — как умеренный: тот же бросок эпохи
        for e in 0..100 {
            assert_eq!(
                roll_weather(seed, e, Some("palms")),
                roll_weather(seed, e, None)
            );
        }
    }

    #[test]
    fn fog_band_strength() {
        assert_eq!(fog_strength(1.0, MapWeather::Clear), 1.0);
        assert_eq!(fog_strength(0.125, MapWeather::Clear), 0.5);
        assert!(fog_strength(1.0, MapWeather::Fog) > fog_strength(1.0, MapWeather::Rain));
        assert!(haze(MapWeather::Fog) > haze(MapWeather::Rain));
        assert_eq!(haze(MapWeather::Clear), 0.0);
        assert_eq!(particle_count(MapWeather::Fog), 0);
        assert!(particle_count(MapWeather::Rain) > 0);
    }

    #[test]
    fn rain_columns_match_sheet_slopes() {
        assert_eq!(rain_column(0.0), 2);
        assert_eq!(rain_column(0.33), 3);
        assert_eq!(rain_column(-0.7), 0);
        assert_eq!(rain_column(5.0), 4);
    }

    #[test]
    fn foam_directions_clockwise_from_south() {
        // лист worldfoam: столбец 0 — гребень внизу (к зрителю), 8 — влево, 16 — вверх, 24 — вправо
        assert_eq!(foam_dir(Vec2::new(0.0, 1.0)), Some(0));
        assert_eq!(foam_dir(Vec2::new(-1.0, 0.0)), Some(8));
        assert_eq!(foam_dir(Vec2::new(0.0, -1.0)), Some(16));
        assert_eq!(foam_dir(Vec2::new(1.0, 0.0)), Some(24));
        assert_eq!(foam_dir(Vec2::ZERO), None);
        for d in 0..32u8 {
            assert_eq!(foam_dir(foam_vec(d)), Some(d));
        }
    }

    #[test]
    fn shore_wave_runs_from_water_to_land() {
        // вода сверху (север), суша снизу: волна идёт на юг — столбец 0
        let mut g = [[false; 5]; 5];
        for row in g.iter_mut().take(2) {
            *row = [true; 5];
        }
        assert_eq!(shore_wave(&g), Some(0));
        // вода справа (восток): волна на запад — 8
        let mut g = [[false; 5]; 5];
        for row in g.iter_mut() {
            row[3] = true;
            row[4] = true;
        }
        assert_eq!(shore_wave(&g), Some(8));
        assert_eq!(shore_wave(&[[true; 5]; 5]), None);
        assert_eq!(shore_wave(&[[false; 5]; 5]), None);
    }
}
