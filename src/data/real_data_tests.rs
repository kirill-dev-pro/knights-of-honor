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

// --- Q3: WorldData, гербы, семьи, окна, шрифты (полная RU 1.05) ---

use crate::data::bft::BftFont;
use crate::data::screens::{IRect, WindowLayout};
use crate::data::world::{Period, WorldData, WorldSources};

fn world() -> WorldData {
    let f = |n: &str| asset(&format!("data/{n}.json"));
    let (kp, names, b, pr, her, kings, texts) = (
        f("kingdoms_provinces"),
        f("names_en_ru"),
        f("buildings"),
        f("provinces"),
        f("heraldry"),
        f("kings"),
        f("ui_texts"),
    );
    WorldData::from_sources(&WorldSources {
        kingdoms_provinces: &kp,
        names_en_ru: &names,
        buildings: &b,
        provinces: &pr,
        heraldry: &her,
        kings: &kings,
        ui_texts: &texts,
    })
    .expect("WorldData")
}

#[test]
fn provinces_168_granada_first() {
    let w = world();
    assert_eq!(w.provinces.len(), 168);
    let g = w.province(1).unwrap();
    assert_eq!(g.key, "Granada");
    assert_eq!(g.name.ru, "Гранада");
    assert_eq!(g.name.en, "Granada");
    assert_eq!(g.castle_pt, [223, 1444]);
    assert_eq!(g.climate.as_deref(), Some("palms"));
    assert_eq!(g.religion.as_deref(), Some("muslim"));
    assert_eq!(g.rural.get("village"), Some(&3));
    assert_eq!(w.province(168).unwrap().key, "Hordaland");
    assert!(w.province(0).is_none() && w.province(169).is_none());
    // EN-имя из словаря, не латинский ключ: Navarra → Navarre
    assert_eq!(w.province_by_key("Navarra").unwrap().name.en, "Navarre");
    // castle_level: 3 у 94 провинций, 0 у 73, 2 у одной
    let lvl = |l| w.provinces.iter().filter(|p| p.castle_level == l).count();
    assert_eq!((lvl(3), lvl(0), lvl(2)), (94, 73, 1));
}

#[test]
fn kingdom_counts_per_period() {
    let w = world();
    let counts: Vec<(usize, usize)> = Period::ALL
        .iter()
        .map(|&p| {
            let s = w.period(p);
            (s.kingdoms.len(), s.landed().count())
        })
        .collect();
    assert_eq!(counts, vec![(50, 48), (57, 54), (69, 61)]);
    for p in Period::ALL {
        let s = w.period(p);
        // каждая из 168 провинций кому-то принадлежит, ровно одному
        assert_eq!(s.owner[1..].iter().filter(|o| o.is_some()).count(), 168);
        // столица (если задана) лежит в своих землях
        for k in &s.kingdoms {
            if let Some(c) = k.capital {
                assert!(k.provinces.contains(&c), "{} {}", p.key(), k.key);
            }
        }
    }
    let byz = w.period(Period::Early).kingdom("Byzantia").unwrap();
    assert_eq!(byz.provinces.len(), 17);
    assert!(byz.human); // в Ранней эпохе human = 1 у Англии и Византии
    let germany = w.period(Period::High).kingdom("Germany").unwrap();
    assert_eq!(germany.provinces.len(), 17);
    assert_eq!(germany.name.ru, "Германия");
    // Гранада в Высоком Средневековье — у кого-то из мусульман
    let owner = w.period(Period::High).owner_of(1).unwrap();
    assert_eq!(owner.religion, "muslim");
}

#[test]
fn vassals_high_period() {
    let w = world();
    let s = w.period(Period::High);
    let mut pairs: Vec<(String, String)> = s
        .vassal_pairs()
        .into_iter()
        .map(|(v, l)| (v.key.clone(), l.key.clone()))
        .collect();
    pairs.sort();
    let mut want: Vec<(String, String)> = [
        ("Brittany", "France"),
        ("Wales", "England"),
        ("Pomerania", "Germany"),
        ("Bohemia", "Germany"),
        ("Switzerland", "Germany"),
        ("Italy", "Germany"),
        ("Croatia", "Hungary"),
        ("Athens", "Latins"),
        ("Saloniki", "Latins"),
        ("Kazan", "Golden Horde"),
        ("Ryazan", "Golden Horde"),
        ("Muscovy", "Golden Horde"),
        ("Serbia", "Bulgaria"),
    ]
    .iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect();
    want.sort();
    assert_eq!(pairs, want);
    assert_eq!(w.period(Period::Early).vassal_pairs().len(), 1); // Лотарингия → Франция
    assert_eq!(w.period(Period::Late).vassal_pairs().len(), 5);
}

#[test]
fn royal_families_and_names() {
    let w = world();
    let s = w.period(Period::High);
    let eng = s.kingdom("England").unwrap();
    assert!(eng.human);
    assert_eq!(eng.name.ru, "Англия");
    let fam = eng.family.as_ref().unwrap();
    let king = fam.king.as_ref().unwrap();
    assert_eq!(king.name, "Richard I");
    assert!(
        king.skills
            .iter()
            .any(|k| k.skill == "conqueror" && k.level == 2)
    );
    assert_eq!(fam.queen.as_ref().unwrap().name, "Martha");
    let ger = s.kingdom("Germany").unwrap().family.as_ref().unwrap();
    assert_eq!(ger.king.as_ref().unwrap().name, "Frederick I Barbarossa");
    assert_eq!(ger.princes.len(), 2);
    // Семья: файл `kings/<имя>;<эпоха>.txt` с тем же именем (47/50/64), иначе другое написание той же
    // эпохи или файл соседней эпохи (crate::data::campaign) — 50/55/68, пробелы только у безземельных.
    let fams: Vec<usize> = Period::ALL
        .iter()
        .map(|&p| {
            w.period(p)
                .kingdoms
                .iter()
                .filter(|k| k.family.is_some())
                .count()
        })
        .collect();
    assert_eq!(fams, vec![50, 55, 68]);
    // словари: профессия cleric на диске RU 1.05 — «миссионер»
    assert_eq!(
        w.names.get("knight_professions", "cleric").unwrap().ru,
        "миссионер"
    );
    assert_eq!(s.label.ru, "Средневековье (XII-XIII века)");
    assert_eq!(w.period(Period::Early).label.ru, "Темные века (X-XI века)");
    // строки интерфейса: акселератор & убран
    assert_eq!(
        w.texts.ru("main_game_toolbar;dynasty").as_deref(),
        Some("Правящая династия")
    );
    assert_eq!(
        w.texts.ru("advantages_dlg;close").as_deref(),
        Some("Закрыть")
    );
    // постройки: на уровне замка 3 доступно больше, чем на 1
    let n = |l| w.buildings_for_castle_level(l).count();
    assert!(n(1) > 0 && n(3) > n(1), "{} {}", n(1), n(3));
}

#[test]
fn heraldry_and_polit_colors() {
    let w = world();
    assert_eq!(w.polit_palette.len(), 256);
    assert_eq!(w.colorization.len(), 16);
    let atlas = w.shield_atlas;
    assert_eq!(atlas.big.cell, [67, 83]);
    assert_eq!(atlas.small.cell, [27, 33]);
    let high = w.period(Period::High);
    let ger = high.kingdom("Germany").unwrap();
    // жёлтая Германия, красная Англия, оливковый Папский престол — как на скриншоте 1.05
    assert_eq!(
        (ger.polit_color_index, ger.polit_color),
        (181, [253, 237, 0])
    );
    assert_eq!(high.kingdom("England").unwrap().polit_color, [180, 18, 23]);
    assert_eq!(high.kingdom("Papacy").unwrap().polit_color, [175, 170, 10]);
    assert_eq!((ger.color1, ger.color2, ger.ornament), (14, 3, 12));
    let hl = w.period(Period::Early).kingdom("Highlands").unwrap();
    assert_eq!((hl.color1, hl.color2, hl.ornament), (6, 15, 9));
    for p in Period::ALL {
        for k in &w.period(p).kingdoms {
            assert!((k.shield as u32) < atlas.big.count, "{} {}", p.key(), k.key);
        }
    }
}

#[test]
fn shipped_window_layouts_parse() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/assets/ui/screens");
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        let l = WindowLayout::from_bytes(&std::fs::read(&p).unwrap())
            .unwrap_or_else(|| panic!("{}", p.display()));
        assert!(l.rect.w > 0 && l.rect.h > 0, "{}", p.display());
        n += 1;
    }
    assert_eq!(n, 12);
    let main = WindowLayout::from_bytes(&asset("ui/screens/main_world.in2")).unwrap();
    assert_eq!(main.rect, IRect::new(0, 600, 1024, 200));
    let dynasty = main.control("dynasty").unwrap();
    assert_eq!(
        dynasty.rect.offset(main.rect.x, main.rect.y),
        IRect::new(183, 712, 59, 57)
    );
    assert_eq!(dynasty.id, Some(16000));
    assert_eq!(
        dynasty.tooltip.as_deref(),
        Some("main_game_toolbar;dynasty")
    );
    let ki = WindowLayout::from_bytes(&asset("ui/screens/kingdom_info.in2")).unwrap();
    assert_eq!(ki.rect, IRect::new(212, 82, 594, 504));
    assert_eq!(
        ki.close_button().unwrap().rect,
        IRect::new(556, 473, 29, 29)
    );
    assert_eq!(
        ki.control("title").unwrap().text.as_deref(),
        Some("kingdominfodlg;title")
    );
}

#[test]
fn bft_fonts_have_cyrillic() {
    let pack = crate::game::text::unpack_fonts(&asset("fonts/fonts.dat")).unwrap();
    assert_eq!(pack.len(), crate::game::text::FONT_KEYS.len());
    for (name, bytes) in &pack {
        assert!(crate::game::text::FONT_KEYS.contains(&name.as_str()), "{name}");
        let f = BftFont::parse(bytes).expect(name);
        for ch in ['А', 'Ж', 'я', 'ё', 'A', 'z', '0'] {
            if ch == 'ё' {
                continue; // в части шрифтов нет «ё» — пишем «е», как сама игра
            }
            assert!(f.glyphs.contains_key(&ch), "{name}: нет {ch}");
        }
        assert!(f.measure("Гранада") > 20.0, "{name}");
        let atlas = f.build_atlas(512);
        assert!(atlas.height.is_power_of_two() && atlas.rects.contains_key(&'Ж'));
    }
}

// ---- Q3b: сетки стратегической карты (`web/assets/maps/world/*.dt`, байт в байт `Maps/Europe/map/`)

fn grids() -> crate::data::worldmap::WorldGrids {
    use crate::data::worldmap::{WORLD_FILES, WorldGrids};
    let bytes: Vec<Vec<u8>> = WORLD_FILES
        .iter()
        .map(|f| asset(&format!("maps/world/{f}.dt")))
        .collect();
    WorldGrids::from_files(std::array::from_fn(|i| bytes[i].as_slice())).expect("сетки мира")
}

#[test]
fn realms_dt_matches_province_table() {
    let g = grids();
    let w = world();
    let hist = g.realms.histogram();
    // клетка замка — в своей провинции, число клеток = surface из realms.ini — у всех 168
    for p in &w.provinces {
        assert_eq!(
            g.realms
                .province(p.castle_pt[0] as i64, p.castle_pt[1] as i64),
            Some(p.id),
            "{}",
            p.key
        );
        assert_eq!(hist[p.id as usize], p.surface, "{}", p.key);
    }
    // 48 морей
    let seas = (crate::data::worldmap::SEA_BASE as usize..256)
        .filter(|&c| hist[c] > 0)
        .count();
    assert_eq!(seas, 48);
}

#[test]
fn world_grids_counts() {
    let g = grids();
    // числа из разбора Q3b (prepare_assets.py, numpy)
    assert_eq!(g.trees.filled_blocks, 2223);
    assert_eq!(g.trees.count_nonzero(), 628_346);
    assert_eq!(g.roads.filled_blocks, 1382);
    assert_eq!(g.roads.count_nonzero(), 78_358);
    assert_eq!((g.shores.side, g.shores.count_nonzero()), (448, 8598));
    assert_eq!(g.rivers.count_nonzero(), 2479);
    // все номера текстур в вершинах описаны в strat.json, тайлы — в атласе
    let defs = crate::data::strat::StratDefs::from_json(&asset("data/strat.json")).unwrap();
    let known = defs.terrain_indices();
    let mut used = [false; 256];
    for &v in &g.textures.data {
        used[v as usize] = true;
    }
    for (i, _) in used.iter().enumerate().filter(|(_, u)| **u) {
        assert!(known.contains(&(i as u8)), "нет текстуры idx {i}");
    }
    for (grid, prefix) in [
        (&g.roads, "road"),
        (&g.shores, "shore"),
        (&g.rivers, "river"),
    ] {
        let mut seen = [false; 256];
        for &v in &grid.data {
            seen[v as usize] = true;
        }
        for v in (1..256).filter(|&v| seen[v]) {
            assert!(
                defs.sprites.contains_key(&format!("{prefix}_{v}")),
                "нет тайла {prefix}_{v}"
            );
        }
    }
    // освещение: ровная земля ≈ 240
    let flat = g
        .light
        .data
        .iter()
        .filter(|&&v| (236..=244).contains(&v))
        .count();
    assert!(flat > g.light.data.len() / 2);
    // зоны лежат в своих провинциях (допуск — соседняя клетка у границы)
    let mut off = 0;
    for z in &defs.zone_list {
        let p = g.realms.province_at_world(z.1 as f32, z.2 as f32);
        if p != Some(z.3) {
            off += 1;
        }
    }
    assert!(
        off * 50 < defs.zone_list.len(),
        "зон не в своей провинции: {off}"
    );
}

#[test]
fn strat_defs_cover_towns_and_zones() {
    let defs = crate::data::strat::StratDefs::from_json(&asset("data/strat.json")).unwrap();
    for c in 1..=3 {
        for lv in 0..12 {
            assert!(defs.town(c, lv).is_some(), "castle_{c}_{lv}");
        }
    }
    for z in &defs.zone_list {
        assert!(defs.zone("euro", &z.0, 0, false).is_some(), "{}", z.0);
    }
    for era in ["800", "1000", "1200"] {
        assert_eq!(defs.devlevels[era].castle_levels.len(), 4);
    }
    for k in 1..=5 {
        for v in 0..5 {
            assert!(defs.tree_sprite(k, v).is_some());
        }
    }
    assert!(defs.objects.len() > 14_000);
    assert_eq!(defs.army.dirs, 8);
}

#[test]
fn declension_covers_provinces_and_kingdoms() {
    let d = crate::data::declension::Declension::from_json(&asset("data/declension.json")).unwrap();
    let w = world();
    for p in &w.provinces {
        assert!(
            d.form(&p.key, "prep").is_some(),
            "нет падежей области {}",
            p.key
        );
    }
    for period in Period::ALL {
        for k in &w.period(period).kingdoms {
            assert!(
                d.form(&k.key, "gen").is_some(),
                "нет падежей государства {}",
                k.key
            );
        }
    }
    let england = w
        .period(Period::High)
        .kingdoms
        .iter()
        .find(|k| k.key == "England")
        .unwrap();
    assert_eq!(
        d.expand("Придворные рыцари <KINGDOM:gen>", Some(&england.key), None),
        "Придворные рыцари Англии"
    );
}

// --- Q4: старт кампании — семьи по содержанию, титулы, сложность, список выбора ---

#[test]
fn families_cover_every_landed_kingdom() {
    use crate::data::campaign::FamilySource;
    let w = world();
    let mut by_source = [[0usize; 4]; 3];
    for p in Period::ALL {
        let s = w.period(p);
        for k in &s.kingdoms {
            let slot = match k.family_source {
                FamilySource::Exact => 0,
                FamilySource::Alias(_) => 1,
                FamilySource::OtherPeriod(..) => 2,
                FamilySource::Gap => 3,
            };
            by_source[p.index()][slot] += 1;
            assert_eq!(
                k.family.is_some(),
                k.family_source != FamilySource::Gap,
                "{}",
                k.key
            );
            // пробел допустим только у безземельных
            if k.family_source == FamilySource::Gap {
                assert!(k.provinces.is_empty(), "{} {} без семьи", p.key(), k.key);
            }
        }
    }
    // точные / другое написание / соседняя эпоха / пробел
    assert_eq!(by_source[0], [47, 1, 2, 0]);
    assert_eq!(by_source[1], [50, 4, 1, 2]);
    assert_eq!(by_source[2], [64, 2, 2, 1]);
    let high = w.period(Period::High);
    let fam = |s: &crate::data::world::PeriodSetup, key: &str| {
        s.kingdom(key)
            .unwrap()
            .family
            .as_ref()
            .unwrap()
            .king
            .as_ref()
            .unwrap()
            .name
            .clone()
    };
    // по содержанию: Киев 1000 — файл ukraine (князь Ростислав), Тевтонский орден — teuton knights
    assert_eq!(
        high.kingdom("Kiev").unwrap().family_source,
        FamilySource::Alias("ukraine")
    );
    assert!(fam(high, "Kiev").contains("Rostislav"));
    assert_eq!(
        high.kingdom("Teuton order").unwrap().family_source,
        FamilySource::Alias("teuton knights")
    );
    assert_eq!(
        w.period(Period::Early)
            .kingdom("Suzdal")
            .unwrap()
            .family_source,
        FamilySource::OtherPeriod(Period::Late, "suzdal")
    );
    for gap in ["Damask", "Syria"] {
        assert_eq!(high.kingdom(gap).unwrap().family_source, FamilySource::Gap);
    }
}

fn campaign() -> crate::data::campaign::CampaignData {
    crate::data::campaign::CampaignData::from_json(&asset("data/campaign.json"))
        .expect("campaign.json")
}

#[test]
fn titles_descriptions_and_difficulty_labels() {
    use crate::data::campaign::{StartDifficulty, playable};
    let w = world();
    let c = campaign();
    // титулы по культуре: султан, император, царь, князь; по умолчанию — король
    assert_eq!(c.king_title_ru(Period::High, "England"), Some("король"));
    assert_eq!(c.king_title_ru(Period::High, "Muscovy"), Some("князь"));
    let ru_titles: Vec<&str> = Period::ALL
        .iter()
        .flat_map(|&p| w.period(p).kingdoms.iter().map(move |k| (p, k)))
        .filter_map(|(p, k)| c.king_title_ru(p, &k.key))
        .collect();
    for t in ["султан", "император", "царь", "халиф", "хан"] {
        assert!(ru_titles.contains(&t), "нет титула {t}");
    }
    // у каждого государства каждой эпохи есть титулы
    for p in Period::ALL {
        for k in &w.period(p).kingdoms {
            assert!(c.titles(p, &k.key).is_some(), "{} {}", p.key(), k.key);
        }
    }
    assert!(
        c.description("England")
            .unwrap()
            .starts_with("Государство Англия")
    );
    assert!(c.description("Epir").unwrap().starts_with("С падением"));
    // diff_levels.ini: normal = 3,4
    assert_eq!(c.difficulty(1), StartDifficulty::Hard);
    assert_eq!(c.difficulty(2), StartDifficulty::Hard);
    assert_eq!(c.difficulty(3), StartDifficulty::Normal);
    assert_eq!(c.difficulty(4), StartDifficulty::Normal);
    assert_eq!(c.difficulty(5), StartDifficulty::Easy);
    let eng = w.period(Period::High).kingdom("England").unwrap();
    assert_eq!(c.difficulty(eng.provinces.len()), StartDifficulty::Easy); // 8 провинций
    assert_eq!(c.ru("mainwnd;main_single"), Some("Один игрок"));
    assert_eq!(c.ru("singlewnd;europe"), Some("НОВАЯ КАМПАНИЯ"));
    // список выбора: все с землёй, кроме Папства; кадр VM 19 — 53 строки в 1000, первая «Анатолия»
    let high = w.period(Period::High);
    let list = playable(high);
    assert_eq!(list.len(), 53);
    assert_eq!(high.kingdoms[list[0]].name.ru, "Анатолия");
    assert_eq!(high.kingdoms[list[1]].name.ru, "Англия");
    assert_eq!(high.kingdoms[*list.last().unwrap()].name.ru, "Эпир");
    let n: Vec<usize> = Period::ALL
        .iter()
        .map(|&p| playable(w.period(p)).len())
        .collect();
    assert_eq!(n, vec![47, 53, 60]);
}

// ---- Q26: прибой у берегов (`strat_tex::coarse_texture`, канал b — столбец листа пены + 1)

#[test]
fn coast_waves_follow_shores() {
    let g = grids();
    let t = crate::view::strat_tex::coarse_texture(&g);
    assert_eq!(t.len(), 448 * 448 * 4);
    let cells: Vec<&[u8]> = t.chunks(4).collect();
    let waves = cells.iter().filter(|c| c[2] > 0).count();
    let shores = cells.iter().filter(|c| c[0] > 0).count();
    let shores_waved = cells.iter().filter(|c| c[0] > 0 && c[2] > 0).count();
    let dirs: std::collections::BTreeSet<u8> =
        cells.iter().filter(|c| c[2] > 0).map(|c| c[2]).collect();
    // берег (клетка 64 px с водой и сушей среди 5 × 5 вершин) совпадает с тайлами wshores.dt: 8598 из 8598
    assert_eq!((waves, shores, shores_waved), (8598, 8598, 8598));
    // окно 9 × 9 даёт все 32 направления листа пены
    assert_eq!(dirs, (1..=32).collect());
}
