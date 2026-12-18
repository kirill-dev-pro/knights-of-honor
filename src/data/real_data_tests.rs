//! Headless-тесты декодера политкарты на настоящих данных демо (`web/assets/maps/realms.bmp`,
//! байт в байт `extracted/demo/Maps/Europe/politmap/realms.bmp`) и таблице провинций.

use crate::data::politmap::PoliticalMap;
use crate::data::provinces::ProvinceTable;

fn asset(rel: &str) -> Vec<u8> {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("web/assets")
        .join(rel);
    std::fs::read(&p).unwrap_or_else(|e| {
        panic!(
            "{}: {e} — соберите ассеты: python3 web/prepare_assets.py",
            p.display()
        )
    })
}

fn load() -> (PoliticalMap, ProvinceTable) {
    let map = PoliticalMap::from_bmp(&asset("maps/realms.bmp")).expect("realms.bmp");
    let table = ProvinceTable::from_json(&asset("data/provinces.json")).expect("provinces.json");
    (map, table)
}

#[test]
fn dimensions_and_id_set() {
    let (map, table) = load();
    assert_eq!((map.width(), map.height()), (1400, 1400));
    assert_eq!(table.provinces.len(), 168);
    assert_eq!(
        table.world_size_pels,
        crate::data::politmap::WORLD_SIZE_PELS
    );
    let counts = map.pixel_counts();
    // на карте ровно провинции 1..=168 и море (0), без лишних номеров
    let present: Vec<usize> = (1..256).filter(|&i| counts[i] > 0).collect();
    assert_eq!(present, (1..=168).collect::<Vec<_>>());
    // море — самая большая «область»: 798 803 пикселя из 1 960 000
    assert_eq!(counts[0], 798_803);
}

#[test]
fn every_castle_lies_in_its_province() {
    let (map, table) = load();
    for p in &table.provinces {
        let (x, y) = map.grid_to_pixel(p.castle_pt[0], p.castle_pt[1]);
        assert_eq!(
            map.province_at(x as i64, y as i64),
            Some(p.id),
            "замок {} ({}) в пикселе {x},{y}",
            p.id,
            p.name
        );
    }
}

#[test]
fn province_pixels_lie_within_realms_ini_bounds() {
    // bounds из realms.ini (сетка 1792) и пиксели политкарты совпадают с точностью до 4 px.
    // В данных есть ровно 4 «шальных» одиночных пикселя вне своей провинции (у Samogita 22,
    // Epirus 32, Corsica 41, Saxony 42; у Epirus и Corsica — через отдельные индексы палитры 63 и 65).
    let (map, table) = load();
    let margin = 4.0;
    let scale = map.width() as f32 / crate::data::politmap::REALMS_GRID as f32;
    let mut stray = Vec::new();
    for (i, &id) in map.ids().iter().enumerate() {
        if id == 0 {
            continue;
        }
        let (x, y) = (
            (i % map.width() as usize) as f32,
            (i / map.width() as usize) as f32,
        );
        let b = table
            .get(id)
            .expect("id из карты есть в таблице")
            .bounds
            .map(|v| v as f32 * scale);
        let inside =
            x >= b[0] - margin && x <= b[2] + margin && y >= b[1] - margin && y <= b[3] + margin;
        if !inside {
            stray.push(id);
        }
    }
    stray.sort();
    assert_eq!(stray, vec![22, 32, 41, 42]);
}

#[test]
fn known_points() {
    let (map, table) = load();
    let name = |x: i64, y: i64| {
        map.province_at(x, y)
            .and_then(|id| table.get(id))
            .map(|p| p.name.as_str())
    };
    assert_eq!(name(0, 0), None); // угол карты — море
    assert_eq!(name(850, 420), None); // Балтика
    assert_eq!(name(400, 1000), None); // Средиземное море у Балеар
    assert_eq!(name(700, 300), Some("Gotland")); // юг Швеции (Götaland)
    // castle_pt × 1400/1792
    assert_eq!(name(174, 1128), Some("Granada"));
    assert_eq!(name(752, 648), Some("Bohemia"));
    assert_eq!(name(1232, 828), Some("Crimea"));
}
