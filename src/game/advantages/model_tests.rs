//! Тесты чистой модели окна преимуществ: строки против таблиц ядра, разметка 1.05, перенос с выделением,
//! геометрия `advantages.in2` / `importexotics.in2` / `advcomplete.in2`, подсказки на настоящем мире.

use std::sync::OnceLock;

use super::*;
use crate::data::world::{Period, WorldData, WorldSources};
use crate::sim::SimConfig;
use crate::sim::tables::SimSources;

fn read(rel: &str) -> Vec<u8> {
    std::fs::read(format!("{}/web/assets/{rel}", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn tables() -> &'static SimTables {
    static T: OnceLock<SimTables> = OnceLock::new();
    T.get_or_init(|| {
        let b: Vec<Vec<u8>> = SimSources::FILES
            .iter()
            .map(|f| read(&format!("data/{f}")))
            .collect();
        SimTables::from_sources(&SimSources {
            constants: &b[0],
            buildings: &b[1],
            goods: &b[2],
            advantages: &b[3],
            happiness_rebels: &b[4],
            religion: &b[5],
            skills: &b[6],
            units: &b[7],
            kingdoms_provinces: &b[8],
        })
        .expect("SimTables")
    })
}

fn world_data() -> &'static WorldData {
    static W: OnceLock<WorldData> = OnceLock::new();
    W.get_or_init(|| {
        let f = |n: &str| read(&format!("data/{n}.json"));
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
    })
}

fn texts() -> AdvTexts {
    AdvTexts::parse(&read("data/advantages_texts.json")).unwrap()
}

fn layout(rel: &str) -> WindowLayout {
    WindowLayout::from_bytes(&read(rel)).unwrap_or_else(|| panic!("{rel}"))
}

/// Строка найдена (без строки [`AdvTexts::s`] возвращает ключ `таблица;ключ` — без пробелов).
fn found(s: &str) -> bool {
    !s.is_empty() && (s.contains(' ') || !s.contains(';'))
}

/// Моноширинная «мера» для тестов переноса: 7 px на символ.
fn mono(s: &str) -> f32 {
    s.chars().count() as f32 * 7.0
}

#[test]
fn texts_match_core_tables_and_cover_every_card_and_good() {
    let t = tables();
    let x = texts();
    x.check(t).unwrap();
    assert_eq!(x.goods_order.len(), GOODS_TOTAL);
    for a in Advantage::ALL {
        for s in [x.adv_name(a), x.adv_desc(a), x.adv_en(a)] {
            assert!(found(&s), "{}: {s}", a.id());
        }
        // 8 ячеек значков на место — хватает всем (больше всего у «Шелкового пути»: 8)
        assert!(x.requires(a).len() <= VAL_COLS * VAL_ROWS, "{}", a.id());
    }
    assert_eq!(x.requires(Advantage::SilkRoute).len(), 8);
    assert_eq!(
        x.adv_name(Advantage::GloriousConquest),
        "Великое завоевание"
    );
    assert_eq!(x.adv_en(Advantage::GloriousConquest), "Glorious Conquest");
    // порядок значков — как в economy/advantages.in2, не по индексу товара
    let gc: Vec<&str> = x
        .requires(Advantage::GloriousConquest)
        .iter()
        .map(|g| x.good_id(*g))
        .collect();
    assert_eq!(gc, ["leather", "horses", "silver", "dyes", "silk"]);
    for g in 0..GOODS_TOTAL as GoodId {
        for s in [x.good_name(g), x.good_desc(g), x.good_en(g)] {
            assert!(found(&s), "{}: {s}", x.good_id(g));
        }
        assert_eq!(is_exotic(g), t.goods[g as usize].exotic);
    }
    assert_eq!(x.good_name(t.good("gems").unwrap()), "Драгоценные камни");
    assert_eq!(x.good_en(t.good("gems").unwrap()), "Gemstones");
    assert_eq!(x.good_en(t.good("books").unwrap()), "Illustrated Books");
    assert_eq!(x.s("advantagescomplete;title"), "Малая победа");
    assert_eq!(x.s("exoticswnd;caption"), "Импорт редких товаров");
    assert_eq!(
        button_label(&x.s("advantagescomplete;accept")),
        "Принять малую победу"
    );
}

#[test]
fn markup_highlight_percent_and_newline() {
    let r = parse_markup("боевой дух повысится (%4+3%).");
    assert_eq!(
        r,
        vec![
            Run {
                text: "боевой дух повысится (".into(),
                hl: false
            },
            Run {
                text: "+3".into(),
                hl: true
            },
            Run {
                text: ").".into(),
                hl: false
            },
        ]
    );
    // `%%` — знак процента; в «Тайном ордене» выделение закрыто третьим `%`
    let so = parse_markup("возрастут на %410%%%.");
    assert_eq!(
        so[1],
        Run {
            text: "10%".into(),
            hl: true
        }
    );
    assert_eq!(
        so[2],
        Run {
            text: ".".into(),
            hl: false
        }
    );
    // в «Крепости» закрывающего `%` нет — выделено до конца строки
    let gf = parse_markup("надежнее на %430%%.");
    assert_eq!(
        gf.last().unwrap(),
        &Run {
            text: "30%.".into(),
            hl: true
        }
    );
    // `%п…` (опечатка файла у пергамента) — не цифра: просто конец (несуществующего) выделения
    assert_eq!(plain("в %пергаментных цехах%."), "в пергаментных цехах.");
    assert_eq!(
        plain("правление,@@довольствовавшись"),
        "правление,\n\nдовольствовавшись"
    );
    // все описания разбираются без потери текста
    let x = texts();
    for a in Advantage::ALL {
        let p = plain(&x.adv_desc(a));
        assert!(
            !p.contains('%') || a == Advantage::GreatFortress || a == Advantage::SecretOrder,
            "{p}"
        );
    }
    assert!(plain(&x.adv_desc(Advantage::SecretOrder)).ends_with("возрастут на 10%."));
}

#[test]
fn wrap_keeps_highlight_inside_and_across_words() {
    let runs = parse_markup("%4Великое завоевание% укрепит мощь (%4+3%).");
    // 20 символов в строке
    let lines = wrap_runs(&runs, 140.0, mono);
    let text: Vec<String> = lines
        .iter()
        .map(|l| l.pieces.iter().map(|p| p.text.as_str()).collect())
        .collect();
    assert_eq!(text, ["Великое завоевание", "укрепит мощь (+3)."]);
    // «Великое завоевание» — один выделенный кусок с пробелом внутри
    assert_eq!(lines[0].pieces.len(), 1);
    assert!(lines[0].pieces[0].hl);
    // «(+3).» — слово из трёх кусков: x считается от начала строки
    let l1 = &lines[1].pieces;
    assert_eq!(l1.len(), 3);
    assert_eq!((l1[1].text.as_str(), l1[1].hl), ("+3", true));
    assert_eq!(l1[1].x, mono("укрепит мощь ("));
    assert_eq!(lines[1].width, mono("укрепит мощь (+3)."));
    // перевод строки `@`
    let nl = wrap_runs(&parse_markup("а@@б"), 100.0, mono);
    assert_eq!(nl.len(), 3);
    assert!(nl[1].pieces.is_empty());
    // слово длиннее строки не теряется
    let long = wrap_runs(&parse_markup("коротко Длиннющеедлиннющееслово"), 50.0, mono);
    assert_eq!(long.len(), 2);
}

#[test]
fn card_geometry_from_advantages_in2() {
    let l = layout("ui/screens/advantages.in2");
    let cards = card_geometry(&l);
    assert_eq!(cards.len(), Advantage::ALL.len());
    // ряд 1: картина `adv_image` 11,103 в месте 47,47; значки сверху (val_1 4,4)
    assert_eq!(cards[0].slot, IRect::new(47, 47, 150, 260));
    assert_eq!(cards[0].image, IRect::new(58, 150, CARD_W, CARD_H));
    assert_eq!(cards[0].val, IRect::new(51, 51, VAL_SIZE, VAL_SIZE));
    assert_eq!(cards[4].image.x, 833 + 11);
    // ряд 2: картина 13,12 — сверху, значки снизу (val_1 y = 190)
    assert_eq!(cards[5].image, IRect::new(60, 476, CARD_W, CARD_H));
    assert_eq!(cards[5].val, IRect::new(50, 654, VAL_SIZE, VAL_SIZE));
    for (i, c) in cards.iter().enumerate() {
        // все 8 значков — на свитке над/под картиной, не на ней и не за краем экрана
        for v in 0..VAL_COLS * VAL_ROWS {
            let r = c.val_rect(v);
            assert!(r.x >= 0 && r.x + r.w <= 1024 && r.y + r.h <= 768, "{i}/{v}");
            let overlap = r.y < c.image.y + c.image.h && r.y + r.h > c.image.y;
            assert!(!overlap, "значок {v} места {i} на картине");
        }
        let s = c.select_rect();
        assert_eq!((s.w, s.h), (SELECT_W, SELECT_H));
        assert!(s.x < c.image.x && s.y < c.image.y);
    }
    // значки ряда 4 × 2 с шагом 35
    assert_eq!(cards[0].val_rect(5), IRect::new(51 + 35, 51 + 35, 30, 30));
    let roll = roll_geometry(&l);
    assert_eq!(roll.title, IRect::new(360, 309, 300, 30));
    assert_eq!(roll.text, IRect::new(360, 336, 300, 120));
    assert_eq!(roll.image, IRect::new(210, 314, 145, 147));
    // полоса — между рядами картин
    assert!(
        roll.title.y > cards[0].image.y + CARD_H && roll.text.y + roll.text.h < cards[5].image.y
    );
}

#[test]
fn import_and_dialog_geometry() {
    let g = import_geometry(&layout("ui/advantages/importexotics.in2"));
    assert_eq!((g.w, g.h), (143, 96));
    assert_eq!(g.title, IRect::new(0, 0, 143, 27));
    assert_eq!(g.cell(0), IRect::new(4, 23, 32, 32));
    assert_eq!(g.cell(6), IRect::new(4 + 2 * 33, 23 + 33, 32, 32));
    assert_eq!(g.icon, IRect::new(1, 1, 30, 30));
    for i in 0..IMPORT_COLS * IMPORT_ROWS {
        let c = g.cell(i);
        assert!(c.x + c.w <= g.w && c.y + c.h <= g.h, "{i}");
    }
    const { assert!(EXOTICS_COUNT < IMPORT_COLS * IMPORT_ROWS) };
    // полоса ввоза — внутри ячейки, растёт до правого края
    let full = g.bar(2, 1.0);
    let c = g.cell(2);
    assert_eq!(full.x + full.w, c.x + c.w - 2);
    assert_eq!(g.bar(2, 0.5).w, full.w / 2);
    assert_eq!(g.bar(2, 0.0).w, 0);
    let d = dialog_geometry(&layout("ui/advantages/advcomplete.in2"));
    assert_eq!(d.rect, IRect::new(205, 169, 613, 430));
    assert_eq!(d.title, IRect::new(205, 170, 613, 40));
    assert_eq!(d.text, IRect::new(205, 257, 613, 100));
    assert_eq!(d.decline, IRect::new(621, 529, 183, 31));
    assert_eq!(d.accept, IRect::new(621, 554, 183, 31));
}

#[test]
fn tooltips_on_a_real_world() {
    let t = tables();
    let x = texts();
    let mut w = SimWorld::new(world_data(), t, Period::High, 0, SimConfig::default());
    let k = w.kingdom_index("England").expect("Англия");
    let wd = world_data();
    let prov = |id: ProvinceId| wd.province(id).map_or("?".into(), |p| p.name.ru.clone());
    let king = |i: usize| format!("#{i}");
    let names = Names {
        province: &prov,
        kingdom: &king,
    };
    let wine = t.good("wine").unwrap();
    let silk = t.good("silk").unwrap();
    let cap = w.kingdoms[k].capital.expect("столица");
    // вина нет: «нужна постройка «Винодельня»»
    w.provinces[cap as usize - 1]
        .town
        .built
        .retain(|b| !t.goods[wine as usize].produced_by.contains(b));
    w.refresh(t);
    let l = good_lines(t, &w, &x, k, wine, &names);
    assert_eq!(l[0], ("Кто производит".to_string(), Tone::Head));
    assert!(
        l.iter()
            .any(|(s, tone)| *tone == Tone::Bad && s.contains("Нужна постройка")),
        "{l:?}"
    );
    assert!(l.iter().any(
        |(s, _)| s.starts_with("Нужен для:") && s.contains(&x.adv_name(Advantage::SecretOrder))
    ));
    // винодельня в столице — источник с именем провинции
    w.provinces[cap as usize - 1]
        .town
        .complete(t, t.b("winery"));
    w.refresh(t);
    assert!(w.kingdoms[k].goods.has(wine));
    let l = good_lines(t, &w, &x, k, wine, &names);
    assert!(
        l.iter()
            .any(|(s, tone)| *tone == Tone::Good && s.contains(&prov(cap))),
        "{l:?}"
    );
    // шёлк: без ввоза — цена и время; с адмиралтейством — ячейка «здесь» с ходом
    let l = good_lines(t, &w, &x, k, silk, &names);
    assert_eq!(l[0].0, "Откуда ввозят");
    assert!(
        l.iter()
            .any(|(s, _)| s.contains("3000 золота, 30 с в пути, затем 100 золота за такт")),
        "{l:?}"
    );
    w.provinces[cap as usize - 1]
        .town
        .complete(t, t.b("harbour"));
    w.provinces[cap as usize - 1]
        .town
        .complete(t, t.b("admiralty"));
    w.kingdoms[k].treasury.gold = 10_000;
    assert_eq!(cell_state(t, &w, k, cap, silk), CellState::Free);
    assert!(
        cell_lines(t, &w, &x, k, cap, silk, &names)[1]
            .0
            .starts_with("Щелчок — заказать: 3000 золота")
    );
    w.order_exotic(t, k, silk, cap).unwrap();
    assert_eq!(
        cell_state(t, &w, k, cap, silk),
        CellState::Here {
            done: 0,
            total: 30_000
        }
    );
    let gems = t.good("gems").unwrap();
    assert_eq!(cell_state(t, &w, k, cap, gems), CellState::Busy);
    let l = good_lines(t, &w, &x, k, silk, &names);
    assert!(
        l.iter()
            .any(|(s, _)| s.contains("В пути через адмиралтейство") && s.contains("0 из 30 с")),
        "{l:?}"
    );
    // карта «Великое завоевание»: шёлка ещё нет
    let c = card_lines(t, &w, &x, k, Advantage::GloriousConquest);
    assert!(
        c.iter()
            .any(|(s, tone)| *tone == Tone::Bad && s.contains(&x.good_name(silk))),
        "{c:?}"
    );
    assert!(counter_line(&w, k).starts_with("Преимуществ: "));
    // мало золота — строка о нехватке
    w.cancel_exotic(t, k, silk).unwrap();
    w.kingdoms[k].treasury.gold = 10;
    let l = cell_lines(t, &w, &x, k, cap, silk, &names);
    assert!(
        l.iter()
            .any(|(s, tone)| *tone == Tone::Bad && s.contains("нужно 3000")),
        "{l:?}"
    );
}
