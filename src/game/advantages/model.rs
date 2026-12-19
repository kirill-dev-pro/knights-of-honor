//! Чистая модель окна «Преимущества державы» и попапа импорта (Q8): строки 1.05 и их разметка, перенос
//! по словам с выделением, геометрия из `.in2`, строки подсказок «кто производит» и «каких товаров не
//! хватает». Bevy здесь нет — всё под тестами (`model_tests.rs`).

use std::collections::HashMap;

use serde::Deserialize;

use crate::data::politmap::ProvinceId;
use crate::data::screens::{IRect, WindowLayout};
use crate::game::town::model::{SlotView, slots};
use crate::sim::goods::{GoodSource, exotic_upkeep};
use crate::sim::tables::{Advantage, BuildingId, EXOTICS_COUNT, GOODS_COUNT, GoodId, SimTables};
use crate::sim::town::Town;
use crate::sim::world::SimWorld;

/// 19 ходовых + 7 редких: индекс = [`GoodId`] (атласы `goods.png`, `goods_l.png`).
pub const GOODS_TOTAL: usize = GOODS_COUNT + EXOTICS_COUNT;

/// Значки товаров у картины: `val_cols` 4 × `val_rows` 2, 30×30 с шагом 30 + `val_dx`/`val_dy` 5
/// (ключи `[window]` в `advantages.in2`).
pub const VAL_COLS: usize = 4;
pub const VAL_ROWS: usize = 2;
pub const VAL_SIZE: i32 = 30;
pub const VAL_STEP: i32 = 35;
/// Картина преимущества (`adv_image` 123×146) и большая картинка товара (`<id>_l` 136×136).
pub const CARD_W: i32 = 123;
pub const CARD_H: i32 = 146;
pub const GOOD_L: i32 = 136;
/// Большие картинки товаров в `goods_l.png` — по 13 в ряд.
pub const GOODS_L_PER_ROW: i32 = 13;
/// Золотая рамка наведения `advselect` 148×169.
pub const SELECT_W: i32 = 148;
pub const SELECT_H: i32 = 169;

/// Ячейки импорта: `IEcols` 4 × `IErows` 2, ячейка 32×32, шаг 32 + `IEdx`/`IEdy` 1.
pub const IMPORT_COLS: usize = 4;
pub const IMPORT_ROWS: usize = 2;
pub const IMPORT_CELL: i32 = 32;
pub const IMPORT_STEP: i32 = 33;

// ---------------------------------------------------------------------------------------------
// строки
// ---------------------------------------------------------------------------------------------

/// `data/advantages_texts.json` (`web/prepare_advantages_assets.py`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AdvTexts {
    /// id товаров в порядке [`GoodId`].
    pub goods_order: Vec<String>,
    /// id преимуществ в порядке [`Advantage::ALL`].
    pub advantages_order: Vec<String>,
    /// Нужные товары каждого преимущества — в порядке `economy/advantages.in2` (так стоят значки).
    pub requires: HashMap<String, Vec<String>>,
    /// Английские имена товаров и преимуществ (руководство).
    pub en: HashMap<String, String>,
    /// `таблица;ключ` → строка RU 1.05.
    pub strings: HashMap<String, String>,
}

impl AdvTexts {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| format!("advantages_texts.json: {e}"))
    }

    /// Сверка с таблицами ядра: порядок атласов = [`GoodId`] и [`Advantage::ALL`], требования — те же наборы.
    pub fn check(&self, t: &SimTables) -> Result<(), String> {
        let ids: Vec<&str> = t.goods.iter().map(|g| g.id.as_str()).collect();
        if self.goods_order != ids {
            return Err(format!(
                "порядок товаров {:?} ≠ ядро {:?}",
                self.goods_order, ids
            ));
        }
        for (i, a) in Advantage::ALL.iter().enumerate() {
            if self.advantages_order.get(i).map(String::as_str) != Some(a.id()) {
                return Err(format!(
                    "преимущество {i}: {:?} ≠ {}",
                    self.advantages_order.get(i),
                    a.id()
                ));
            }
            let mut set = 0u32;
            for g in self.requires(*a) {
                set |= 1 << g;
            }
            if set != t.advantage(*a).requires.0
                || self.requires(*a).len() != self.requires_ids(*a).len()
            {
                return Err(format!("требования {}: не совпадают с ядром", a.id()));
            }
        }
        Ok(())
    }

    /// Строка по ключу `таблица;ключ` (без строки — сам ключ, как `GameData::ru`).
    pub fn s(&self, key: &str) -> String {
        self.strings
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    pub fn good_id(&self, g: GoodId) -> &str {
        self.goods_order.get(g as usize).map_or("?", String::as_str)
    }

    pub fn good_name(&self, g: GoodId) -> String {
        let table = if is_exotic(g) { "exotics" } else { "valuables" };
        self.s(&format!("{table};{}", self.good_id(g)))
    }

    /// Описание с разметкой `%4…%`.
    pub fn good_desc(&self, g: GoodId) -> String {
        let table = if is_exotic(g) {
            "exoticsdesc"
        } else {
            "valuablesdesc"
        };
        self.s(&format!("{table};{}_desc", self.good_id(g)))
    }

    pub fn good_en(&self, g: GoodId) -> String {
        let id = self.good_id(g);
        self.en.get(id).cloned().unwrap_or_else(|| id.to_owned())
    }

    pub fn adv_name(&self, a: Advantage) -> String {
        self.s(&format!("advantages;{}", a.id()))
    }

    /// Описание эффекта с разметкой `%4…%`.
    pub fn adv_desc(&self, a: Advantage) -> String {
        self.s(&format!("advantages;{}_desc", a.id()))
    }

    pub fn adv_en(&self, a: Advantage) -> String {
        self.en
            .get(a.id())
            .cloned()
            .unwrap_or_else(|| a.id().to_owned())
    }

    fn requires_ids(&self, a: Advantage) -> &[String] {
        self.requires.get(a.id()).map_or(&[], Vec::as_slice)
    }

    /// Нужные товары в порядке файла (порядок значков над/под картиной).
    pub fn requires(&self, a: Advantage) -> Vec<GoodId> {
        self.requires_ids(a)
            .iter()
            .filter_map(|id| self.goods_order.iter().position(|g| g == id))
            .map(|i| i as GoodId)
            .collect()
    }
}

pub fn is_exotic(g: GoodId) -> bool {
    g as usize >= GOODS_COUNT
}

/// Преимущества, эффект которых ядру пока не к чему приложить (флаги `ADV_MORALE`, `ADV_SPIES`, `ADV_SIEGE`
/// в docs/SIM.md): боёв, миссий шпионов и осад ещё нет. Строка — когда включится.
pub fn pending_effect(a: Advantage) -> Option<&'static str> {
    match a {
        Advantage::GloriousConquest => Some("Боевой дух войска заработает вместе с битвами (Q15)."),
        Advantage::SecretOrder => {
            Some("Успех тайных операций заработает вместе со шпионскими миссиями (Q13).")
        }
        Advantage::GreatFortress => Some("Защита города заработает вместе с осадами (Q17)."),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// разметка строк 1.05
// ---------------------------------------------------------------------------------------------

/// Кусок строки: текст и выделен ли он.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub hl: bool,
}

/// Разметка строк 1.05: `%<цифра>` — начало выделения (`%4` — зелёным), `%%` — знак процента, `%` перед
/// чем-то другим — конец выделения, `@` — перевод строки (`\n` в [`Run::text`]).
///
/// `надежнее на %430%%.` → «30%.» выделено до конца (закрывающего `%` в файле нет);
/// `возрастут на %410%%%.` → выделено «10%», точка — нет.
pub fn parse_markup(s: &str) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut hl = false;
    let mut cur = String::new();
    let flush = |cur: &mut String, hl: bool, out: &mut Vec<Run>| {
        if !cur.is_empty() {
            out.push(Run {
                text: std::mem::take(cur),
                hl,
            });
        }
    };
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '%' => match it.peek() {
                Some('%') => {
                    it.next();
                    cur.push('%');
                }
                Some(d) if d.is_ascii_digit() => {
                    it.next();
                    flush(&mut cur, hl, &mut out);
                    hl = true;
                }
                _ => {
                    flush(&mut cur, hl, &mut out);
                    hl = false;
                }
            },
            '@' => cur.push('\n'),
            c => cur.push(c),
        }
    }
    flush(&mut cur, hl, &mut out);
    out
}

/// Строка без разметки.
pub fn plain(s: &str) -> String {
    parse_markup(s).into_iter().map(|r| r.text).collect()
}

/// Кусок строки после переноса: смещение от левого края строки, текст, выделение.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub x: f32,
    pub text: String,
    pub hl: bool,
}

/// Строка после переноса: ширина и куски.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WrappedLine {
    pub width: f32,
    pub pieces: Vec<Piece>,
}

/// Перенос по словам в ширину `width` с сохранением выделения (слово может состоять из кусков:
/// `(%4+3%).` — одно слово «(+3).»). `measure` — ширина строки шрифтом.
pub fn wrap_runs(runs: &[Run], width: f32, measure: impl Fn(&str) -> f32) -> Vec<WrappedLine> {
    // слова как части (текст, выделение); None — принудительный перевод строки
    let mut words: Vec<Option<Vec<(String, bool)>>> = Vec::new();
    let mut cur: Vec<(String, bool)> = Vec::new();
    for r in runs {
        for ch in r.text.chars() {
            match ch {
                ' ' | '\t' => {
                    if !cur.is_empty() {
                        words.push(Some(std::mem::take(&mut cur)));
                    }
                }
                '\n' => {
                    if !cur.is_empty() {
                        words.push(Some(std::mem::take(&mut cur)));
                    }
                    words.push(None);
                }
                c => match cur.last_mut() {
                    Some((s, h)) if *h == r.hl => s.push(c),
                    _ => cur.push((c.to_string(), r.hl)),
                },
            }
        }
    }
    if !cur.is_empty() {
        words.push(Some(cur));
    }
    let mut lines: Vec<Vec<(String, bool)>> = vec![Vec::new()];
    let mut text = String::new();
    for w in words {
        let Some(parts) = w else {
            lines.push(Vec::new());
            text.clear();
            continue;
        };
        let word: String = parts.iter().map(|p| p.0.as_str()).collect();
        let line = lines.last_mut().expect("есть строка");
        if text.is_empty() {
            text = word;
            line.extend(parts);
            continue;
        }
        let candidate = format!("{text} {word}");
        if measure(&candidate) > width {
            text = word;
            lines.push(parts);
        } else {
            let hl = line.last().is_some_and(|p| p.1) && parts[0].1;
            line.push((" ".into(), hl));
            line.extend(parts);
            text = candidate;
        }
    }
    lines
        .into_iter()
        .map(|parts| {
            let mut out = WrappedLine::default();
            let mut prefix = String::new();
            for (s, hl) in parts {
                match out.pieces.last_mut() {
                    Some(p) if p.hl == hl => p.text.push_str(&s),
                    _ => out.pieces.push(Piece {
                        x: measure(&prefix),
                        text: s.clone(),
                        hl,
                    }),
                }
                prefix.push_str(&s);
            }
            out.width = measure(&prefix);
            out
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// геометрия
// ---------------------------------------------------------------------------------------------

/// Место преимущества (`[slot_R_C]` класса `CAdvItem`): картина и первый значок товара, в координатах экрана.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardGeo {
    pub slot: IRect,
    pub image: IRect,
    pub val: IRect,
}

impl CardGeo {
    /// Значок `i`-го нужного товара (сетка 4 × 2 от `val_1`).
    pub fn val_rect(&self, i: usize) -> IRect {
        let (c, r) = ((i % VAL_COLS) as i32, (i / VAL_COLS) as i32);
        IRect::new(
            self.val.x + c * VAL_STEP,
            self.val.y + r * VAL_STEP,
            VAL_SIZE,
            VAL_SIZE,
        )
    }

    /// Рамка наведения `advselect` — по центру картины.
    pub fn select_rect(&self) -> IRect {
        IRect::new(
            self.image.x + (self.image.w - SELECT_W) / 2,
            self.image.y + (self.image.h - SELECT_H) / 2,
            SELECT_W,
            SELECT_H,
        )
    }
}

/// Десять мест в порядке [`Advantage::ALL`]: ряд 1 — `slot_1_1…slot_1_5`, ряд 2 — `slot_2_1…slot_2_5`.
pub fn card_geometry(l: &WindowLayout) -> Vec<CardGeo> {
    let mut out: Vec<((i32, i32), CardGeo)> = Vec::new();
    let cs = &l.controls;
    for (i, c) in cs.iter().enumerate() {
        if c.depth != 1 {
            continue;
        }
        let Some(rc) = c.name.strip_prefix("slot_") else {
            continue;
        };
        let mut nums = rc.split('_').filter_map(|n| n.parse::<i32>().ok());
        let (Some(row), Some(col)) = (nums.next(), nums.next()) else {
            continue;
        };
        let kids = cs[i + 1..].iter().take_while(|k| k.depth > 1);
        let mut image = None;
        let mut val = None;
        for k in kids.filter(|k| k.depth == 2) {
            match k.name.as_str() {
                "adv_image" => image = Some(k.rect),
                "val_1" => val = Some(k.rect),
                _ => {}
            }
        }
        let (Some(image), Some(val)) = (image, val) else {
            continue;
        };
        let off = |r: IRect| r.offset(l.rect.x, l.rect.y);
        out.push((
            (row, col),
            CardGeo {
                slot: off(c.rect),
                image: off(image),
                val: off(val),
            },
        ));
    }
    out.sort_by_key(|(k, _)| *k);
    out.into_iter().map(|(_, g)| g).collect()
}

/// Полоса посередине (`roll_title`, `roll_text`, `roll_image`) — в координатах экрана.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollGeo {
    pub title: IRect,
    pub text: IRect,
    pub image: IRect,
}

pub fn roll_geometry(l: &WindowLayout) -> RollGeo {
    let r = |name: &str, def: IRect| {
        l.control(name)
            .map_or(def, |c| c.rect)
            .offset(l.rect.x, l.rect.y)
    };
    RollGeo {
        title: r("roll_title", IRect::new(360, 309, 300, 30)),
        text: r("roll_text", IRect::new(360, 336, 300, 120)),
        image: r("roll_image", IRect::new(210, 314, 145, 147)),
    }
}

/// Табличка импорта `bottom_wnd_importexotics_world.in2` — относительно своего левого верхнего угла.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportGeo {
    pub w: i32,
    pub h: i32,
    pub title: IRect,
    /// Первая ячейка (`import_slot`).
    pub cell0: IRect,
    /// Значок внутри ячейки (`child_0` 1,1 30×30).
    pub icon: IRect,
}

impl ImportGeo {
    /// Ячейка `i` (0…7; редкий товар `GOODS_COUNT + i`, восьмая пустая).
    pub fn cell(&self, i: usize) -> IRect {
        let (c, r) = ((i % IMPORT_COLS) as i32, (i / IMPORT_COLS) as i32);
        IRect::new(
            self.cell0.x + c * IMPORT_STEP,
            self.cell0.y + r * IMPORT_STEP,
            IMPORT_CELL,
            IMPORT_CELL,
        )
    }

    /// Полоса ввоза внутри ячейки: «когда полоса дойдёт до правого края ячейки — товар ваш».
    pub fn bar(&self, i: usize, frac: f32) -> IRect {
        let c = self.cell(i);
        let full = c.w - 4;
        IRect::new(
            c.x + 2,
            c.y + c.h - 5,
            (full as f32 * frac.clamp(0.0, 1.0)).round() as i32,
            3,
        )
    }
}

pub fn import_geometry(l: &WindowLayout) -> ImportGeo {
    let slot = l
        .control("import_slot")
        .map_or(IRect::new(4, 23, 32, 32), |c| c.rect);
    let icon = l
        .controls
        .iter()
        .find(|c| c.name == "child_0" && c.depth == 2)
        .map_or(IRect::new(slot.x + 1, slot.y + 1, 30, 30), |c| c.rect);
    ImportGeo {
        w: l.rect.w,
        h: l.rect.h,
        title: l
            .control("title")
            .map_or(IRect::new(0, 0, 143, 27), |c| c.rect),
        cell0: slot,
        icon: IRect::new(icon.x - slot.x, icon.y - slot.y, icon.w, icon.h),
    }
}

/// Диалог «Малая победа» `message_advcomplete.in2` — в координатах экрана (окно по центру).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogGeo {
    pub rect: IRect,
    pub title: IRect,
    pub text: IRect,
    pub decline: IRect,
    pub accept: IRect,
}

pub fn dialog_geometry(l: &WindowLayout) -> DialogGeo {
    let r = |name: &str, def: IRect| {
        l.control(name)
            .map_or(def, |c| c.rect)
            .offset(l.rect.x, l.rect.y)
    };
    DialogGeo {
        rect: l.rect,
        title: r("dlg_title", IRect::new(0, 1, 613, 40)),
        text: r("text", IRect::new(0, 88, 613, 100)),
        decline: r("decline", IRect::new(416, 360, 183, 31)),
        accept: r("accept", IRect::new(416, 385, 183, 31)),
    }
}

/// Подпись кнопки без амперсанда-«горячей клавиши» (`&Принять малую победу`).
pub fn button_label(s: &str) -> String {
    s.replace('&', "")
}

// ---------------------------------------------------------------------------------------------
// подсказки
// ---------------------------------------------------------------------------------------------

/// Тон строки подсказки (цвет задаёт Bevy-слой).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Head,
    Text,
    Good,
    Bad,
    Dim,
}

/// Имена для подсказок: провинция и государство по-русски (из `GameData`).
pub struct Names<'a> {
    pub province: &'a dyn Fn(ProvinceId) -> String,
    pub kingdom: &'a dyn Fn(usize) -> String,
}

/// Цена заказа редкого товара для державы `k` (скидка таланта «Экономика», флаг `IMPORT_DISCOUNT`).
pub fn import_cost(t: &SimTables, w: &SimWorld, k: usize, g: GoodId) -> i64 {
    let base = t.goods.get(g as usize).map_or(0, |d| d.cost_gold);
    base * (100 - t.king_economy.import_discount(w.kingdoms[k].king_economy)) / 100
}

/// Содержание за такт, если ввозить на один товар больше, чем сейчас (`EXOTIC_UPKEEP`).
pub fn upkeep_with_one_more(t: &SimTables, w: &SimWorld, k: usize) -> i64 {
    let kd = &w.kingdoms[k];
    let n = kd.imports.len() + 1;
    exotic_upkeep(t, n, w.config.exotic_upkeep, kd.king_economy)
        - exotic_upkeep(t, n - 1, w.config.exotic_upkeep, kd.king_economy)
}

fn join(v: &[String]) -> String {
    v.join(", ")
}

/// Правая колонка подсказки товара: «кто производит» (постройки по провинциям, купцы, ввоз через
/// адмиралтейство — с ходом), чего не хватает, для каких преимуществ нужен.
pub fn good_lines(
    t: &SimTables,
    w: &SimWorld,
    texts: &AdvTexts,
    k: usize,
    g: GoodId,
    names: &Names,
) -> Vec<(String, Tone)> {
    let mut out = Vec::new();
    let exotic = is_exotic(g);
    out.push((
        if exotic {
            "Откуда ввозят"
        } else {
            "Кто производит"
        }
        .to_string(),
        Tone::Head,
    ));
    let sources = w.good_sources(t, k, g);
    // свои постройки: «Винодельня: Кент, Эссекс»
    let mut built: Vec<(usize, Vec<String>)> = Vec::new();
    for s in &sources {
        if let GoodSource::Built { province, building } = *s {
            let name = (names.province)(province);
            match built.iter_mut().find(|(b, _)| *b == building) {
                Some((_, v)) => v.push(name),
                None => built.push((building, vec![name])),
            }
        }
    }
    for (b, provs) in &built {
        out.push((
            format!("{}: {}", t.buildings[*b].name, join(provs)),
            Tone::Good,
        ));
    }
    for s in &sources {
        match *s {
            GoodSource::Route { partner } => out.push((
                format!("Ввозит купец из державы {}", (names.kingdom)(partner)),
                Tone::Good,
            )),
            GoodSource::Import {
                province,
                arrived: true,
            } => out.push((
                format!("Ввоз через адмиралтейство: {}", (names.province)(province)),
                Tone::Good,
            )),
            GoodSource::Import {
                province,
                arrived: false,
            } => {
                let (done, total) = w
                    .import_at(k, province)
                    .map_or((0, 1), |i| w.import_progress(t, i));
                out.push((
                    format!(
                        "В пути через адмиралтейство {}: {} из {} с",
                        (names.province)(province),
                        done / 1000,
                        total / 1000
                    ),
                    Tone::Text,
                ));
            }
            GoodSource::Built { .. } => {}
        }
    }
    if sources.is_empty() {
        if exotic {
            out.push((
                format!(
                    "Ввоз через адмиралтейство: {} золота, {} с в пути, затем {} золота за такт.",
                    import_cost(t, w, k, g),
                    t.goods[g as usize].import_ms / 1000,
                    upkeep_with_one_more(t, w, k)
                ),
                Tone::Dim,
            ));
            out.push((
                "Щелкните по адмиралтейству в окне города.".into(),
                Tone::Dim,
            ));
        } else {
            let producers: Vec<String> = t.goods[g as usize]
                .produced_by
                .iter()
                .map(|&b| format!("«{}»", t.buildings[b].name))
                .collect();
            out.push((
                format!("Нет. Нужна постройка {}.", producers.join(" или ")),
                Tone::Bad,
            ));
        }
    }
    let used: Vec<String> = Advantage::ALL
        .iter()
        .filter(|a| t.advantage(**a).requires.has(g))
        .map(|a| texts.adv_name(*a))
        .collect();
    if !used.is_empty() {
        out.push((format!("Нужен для: {}.", join(&used)), Tone::Text));
    }
    if texts.good_id(g) == "horses" {
        out.push((
            "Без лошадей не набрать конницу (найм войск — Q14).".into(),
            Tone::Dim,
        ));
    }
    out
}

/// Правая колонка подсказки картины: какие товары есть, каких не хватает, действует ли эффект.
pub fn card_lines(
    t: &SimTables,
    w: &SimWorld,
    texts: &AdvTexts,
    k: usize,
    a: Advantage,
) -> Vec<(String, Tone)> {
    let kd = &w.kingdoms[k];
    let req = texts.requires(a);
    let (have, miss): (Vec<GoodId>, Vec<GoodId>) = req.iter().partition(|g| kd.goods.has(**g));
    let names = |v: &[GoodId]| -> String {
        join(&v.iter().map(|g| texts.good_name(*g)).collect::<Vec<_>>())
    };
    let mut out = vec![(
        format!("Товары: {} из {}", have.len(), req.len()),
        Tone::Head,
    )];
    if !have.is_empty() {
        out.push((format!("Есть: {}.", names(&have)), Tone::Good));
    }
    if !miss.is_empty() {
        out.push((format!("Не хватает: {}.", names(&miss)), Tone::Bad));
    }
    if kd.advantages.has(a) {
        out.push(("Преимущество получено.".into(), Tone::Good));
        if let Some(p) = pending_effect(a) {
            out.push((p.into(), Tone::Dim));
        }
    } else {
        out.push((
            "Получите все товары — и преимущество придёт само.".into(),
            Tone::Dim,
        ));
    }
    debug_assert!(t.advantage(a).requires.len() as usize == req.len());
    out
}

/// Счётчик внизу окна: «Преимуществ: 3 из 10 · ходовых товаров: 12 из 19 · редких: 1 из 7».
pub fn counter_line(w: &SimWorld, k: usize) -> String {
    let kd = &w.kingdoms[k];
    let common = kd.goods.iter().filter(|g| !is_exotic(*g)).count();
    let rare = kd.goods.iter().filter(|g| is_exotic(*g)).count();
    format!(
        "Преимуществ: {} из {} · ходовых товаров: {} из {} · редких: {} из {}",
        kd.advantages.len(),
        Advantage::ALL.len(),
        common,
        GOODS_COUNT,
        rare,
        EXOTICS_COUNT
    )
}

/// Адмиралтейство или его улучшение (береговая охрана): через них ведётся ввоз редких товаров.
pub fn is_import_building(t: &SimTables, b: BuildingId) -> bool {
    let Some(adm) = t.building("admiralty") else {
        return false;
    };
    b == adm
        || t.buildings
            .get(b)
            .is_some_and(|d| d.upgrade_of == Some(adm))
}

/// Слот колонки города (0…17) с адмиралтейством — щелчок по нему открывает импорт.
pub fn admiralty_slot(t: &SimTables, town: &Town) -> Option<usize> {
    slots(t, town).iter().position(
        |s| matches!(s, SlotView::Built { building, .. } if is_import_building(t, *building)),
    )
}

/// Ячейка импорта: что в ней и что будет по щелчку.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellState {
    /// Можно заказать.
    Free,
    /// Ввозится через это адмиралтейство (`done`/`total` мс).
    Here { done: u64, total: u64 },
    /// Уже ввозится через другое адмиралтейство.
    Elsewhere(ProvinceId),
    /// Адмиралтейство занято другим товаром.
    Busy,
}

pub fn cell_state(t: &SimTables, w: &SimWorld, k: usize, at: ProvinceId, g: GoodId) -> CellState {
    let kd = &w.kingdoms[k];
    if let Some(i) = kd.imports.iter().find(|i| i.good == g) {
        if i.province as ProvinceId == at {
            let (done, total) = w.import_progress(t, i);
            return CellState::Here { done, total };
        }
        return CellState::Elsewhere(i.province as ProvinceId);
    }
    if kd.imports.iter().any(|i| i.province as ProvinceId == at) {
        return CellState::Busy;
    }
    CellState::Free
}

/// Строки панели импорта при наведении на ячейку товара `g`.
pub fn cell_lines(
    t: &SimTables,
    w: &SimWorld,
    texts: &AdvTexts,
    k: usize,
    at: ProvinceId,
    g: GoodId,
    names: &Names,
) -> Vec<(String, Tone)> {
    let mut out = vec![(
        format!("{} ({})", texts.good_name(g), texts.good_en(g)),
        Tone::Head,
    )];
    let gold = w.kingdoms[k].treasury.gold;
    match cell_state(t, w, k, at, g) {
        CellState::Free => {
            let cost = import_cost(t, w, k, g);
            out.push((
                format!(
                    "Щелчок — заказать: {cost} золота, {} с в пути, затем {} золота за такт.",
                    t.goods[g as usize].import_ms / 1000,
                    upkeep_with_one_more(t, w, k)
                ),
                if gold >= cost { Tone::Text } else { Tone::Bad },
            ));
            if gold < cost {
                out.push((format!("Не хватает золота: нужно {cost}."), Tone::Bad));
            }
        }
        CellState::Here { done, total } if done < total => {
            out.push((
                format!("В пути: {} из {} с.", done / 1000, total / 1000),
                Tone::Text,
            ));
            out.push((
                "Щелчок — прекратить ввоз (золото не вернётся).".into(),
                Tone::Dim,
            ));
        }
        CellState::Here { .. } => {
            out.push(("Товар доставлен и ввозится постоянно.".into(), Tone::Good));
            out.push(("Щелчок — прекратить ввоз и содержание.".into(), Tone::Dim));
        }
        CellState::Elsewhere(p) => out.push((
            format!(
                "Уже ввозится через адмиралтейство: {}.",
                (names.province)(p)
            ),
            Tone::Dim,
        )),
        CellState::Busy => out.push((
            "Адмиралтейство уже ввозит другой товар: одно адмиралтейство — один товар.".into(),
            Tone::Bad,
        )),
    }
    out
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
