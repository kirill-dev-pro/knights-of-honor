//! Таблица провинций `web/assets/data/provinces.json` (собирается `web/prepare_assets.py`
//! из `realms.ini` демо и `docs/data/json/kingdoms_provinces.json`).

use serde::Deserialize;

use super::politmap::ProvinceId;

#[derive(Debug, Clone, Deserialize)]
pub struct Province {
    pub id: ProvinceId,
    /// Внутреннее имя из `realms.ini` (`Navarra`).
    pub name: String,
    /// Имя для интерфейса (`Navarre`).
    pub display_name: String,
    /// `[x0, y0, x1, y1]` в сетке 1792×1792.
    pub bounds: [u32; 4],
    /// Точка замка в сетке 1792×1792.
    pub castle_pt: [u32; 2],
    /// Площадь из `realms.ini` (в клетках сетки).
    pub surface: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProvinceTable {
    pub grid_size: u32,
    pub world_size_pels: u32,
    pub provinces: Vec<Province>,
}

impl ProvinceTable {
    pub fn from_json(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }

    pub fn get(&self, id: ProvinceId) -> Option<&Province> {
        // id идут подряд с 1, но не полагаемся на это
        (id as usize)
            .checked_sub(1)
            .and_then(|i| self.provinces.get(i))
            .filter(|p| p.id == id)
            .or_else(|| self.provinces.iter().find(|p| p.id == id))
    }
}
