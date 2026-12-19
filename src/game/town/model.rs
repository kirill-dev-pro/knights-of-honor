//! Окно города — чистая модель без Bevy: геометрия раскладок 1.05 (`buildings.in2`, `elui.in2`,
//! `happiness.in2`), 18 + 3 слота колонки «Улучшения города», ячейки попапа «Доступные улучшения»,
//! тексты подсказок (шаблоны `buildingsui;help_*` и `ui_help;*_bonus`) и строки панели настроений.
//!
//! Строки берутся через замыкание `ru("таблица;ключ")` — так модель тестируется на реальных данных без
//! движка (см. тесты внизу).

use crate::data::screens::IRect;
use crate::sim::happiness::Happiness;
use crate::sim::tables::{
    BonusSite, BuildingId, Faith, Profession, ReligionState, SimTables, Yield,
};
use crate::sim::town::{Availability, Lock, TOWN_SLOTS, Town};

// ---------------------------------------------------------------------------------------------
// Геометрия (координаты окна, y вниз)
// ---------------------------------------------------------------------------------------------

/// `buildings.in2 [title]` (у всех трёх страниц колонки одинаковый).
pub const TITLE: IRect = IRect::new(0, 12, 250, 30);
/// `[building]` 11,147 80×47, `Blddx = -10`, `Blddy = 4` → шаг 70×51; 6 рядов × 3.
const SLOT0: (i32, i32) = (11, 147);
const SLOT_STEP: (i32, i32) = (70, 51);
pub const SLOT_COLS: usize = 3;
/// Иконка постройки внутри слота (`child_0` 9,0 66×42; кадр полосы — 66×41).
pub const ICON_W: i32 = 66;
pub const ICON_H: i32 = 41;
/// Кадры полосы `<постройка>.bmp` 66×205: обычная, стройка (зелёная), «пока нет» (красная),
/// «нет золота» (тёмная), «никогда» (серый камень).
pub const FRAME_NORMAL: u32 = 0;
pub const FRAME_BUILDING: u32 = 1;
pub const FRAME_LOCKED: u32 = 2;
pub const FRAME_POOR: u32 = 3;
pub const FRAME_NEVER: u32 = 4;
/// `[asset]` 25,60 58×58, `Assdx = 11` → шаг 69; 3 особенности провинции.
pub const FEATURE_SLOTS: usize = 3;
pub const FEATURE_SIZE: i32 = 58;

/// Прямоугольник слота `i` (0…17) — весь контрол 80×47.
pub const fn slot_rect(i: usize) -> IRect {
    let (c, r) = ((i % SLOT_COLS) as i32, (i / SLOT_COLS) as i32);
    IRect::new(SLOT0.0 + c * SLOT_STEP.0, SLOT0.1 + r * SLOT_STEP.1, 80, 47)
}

/// Иконка постройки в слоте `i`.
pub const fn slot_icon(i: usize) -> IRect {
    let s = slot_rect(i);
    IRect::new(s.x + 9, s.y, ICON_W, ICON_H)
}

/// Кнопка улучшения в слоте `i` (`[upgrade]` 6,25 19×19).
pub const fn slot_upgrade(i: usize) -> IRect {
    let s = slot_rect(i);
    IRect::new(s.x + 6, s.y + 25, 19, 19)
}

/// Процент стройки в слоте `i` (`[percentage]` 9,24 66×18).
pub const fn slot_percent(i: usize) -> IRect {
    let s = slot_rect(i);
    IRect::new(s.x + 9, s.y + 24, 66, 18)
}

pub const fn feature_rect(i: usize) -> IRect {
    IRect::new(
        25 + i as i32 * (FEATURE_SIZE + 11),
        60,
        FEATURE_SIZE,
        FEATURE_SIZE,
    )
}

/// Нижняя панель стройки (`[progress_icons]` 0,466 и её дети, `[progress]`, `[cancel]`, `[buy]`).
pub mod progress {
    use crate::data::screens::IRect;
    pub const PANEL: IRect = IRect::new(0, 466, 250, 112);
    pub const ICON: IRect = IRect::new(78, 471, 89, 56);
    pub const WORKERS_TXT: IRect = IRect::new(8, 510, 25, 18);
    pub const WORKERS_ICON: IRect = IRect::new(35, 509, 24, 18);
    pub const DONE_TXT: IRect = IRect::new(150, 510, 70, 18);
    pub const DONE_ICON: IRect = IRect::new(220, 509, 24, 18);
    /// `[progress]` 4,516 + `drawpos` 43,15; полоса 154×25.
    pub const BAR: IRect = IRect::new(47, 531, 154, 25);
    pub const CANCEL: IRect = IRect::new(7, 528, 40, 31);
    pub const BUY: IRect = IRect::new(201, 528, 43, 31);
    pub const LABEL: IRect = IRect::new(0, 556, 90, 18);
    pub const NAME: IRect = IRect::new(94, 556, 140, 19);
}

/// Попап «Доступные улучшения» (`elui.in2`, координаты экрана).
pub mod popup {
    use crate::data::screens::IRect;
    pub const RECT: IRect = IRect::new(251, 147, 384, 284);
    pub const TITLE: IRect = IRect::new(0, 10, 384, 30);
    /// `[group1..3]` — вкладки; ширины полос 369/378/363 = 3 кадра.
    pub const TABS: [IRect; 3] = [
        IRect::new(6, 32, 123, 45),
        IRect::new(129, 32, 126, 45),
        IRect::new(255, 32, 121, 45),
    ];
    /// `[child_10]` 14,87 66×41, `Blddx = 6`, `Blddy = 2` → шаг 72×43; 4 ряда × 5.
    pub const COLS: usize = 5;
    pub const CELLS: usize = 20;
    pub const fn cell(i: usize) -> IRect {
        IRect::new(
            14 + (i % COLS) as i32 * 72,
            87 + (i / COLS) as i32 * 43,
            66,
            41,
        )
    }
    /// Кнопка закрытия (`close.rle`, 3 кадра 26×25).
    pub const CLOSE: IRect = IRect::new(346, 254, 26, 25);
}

/// Панель настроений (`happiness.in2`, координаты окна).
pub mod mood {
    use crate::data::screens::IRect;
    pub const RISK_CAPTION: IRect = IRect::new(23, 51, 220, 30);
    pub const RISK_PERC: IRect = IRect::new(180, 53, 45, 30);
    pub const LIST: IRect = IRect::new(5, 90, 250, 360);
    /// Строка группы: иконка 8,4 42×30; подпись с 46; число 165 (29); лицо 200,8.
    pub const ROW_H: i32 = 39;
    pub const ICON: (i32, i32) = (8, 4);
    pub const TEXT_X: i32 = 46;
    pub const QTY: (i32, i32) = (165, 29);
    pub const FACE: (i32, i32) = (200, 8);
}

// ---------------------------------------------------------------------------------------------
// Колонка «Улучшения города»: 18 слотов
// ---------------------------------------------------------------------------------------------

/// Что показывает слот колонки.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotView {
    Empty,
    /// Готовая постройка; `upgrade` — её улучшение (если есть в таблицах); `upgrading` — процент
    /// идущего улучшения.
    Built {
        building: BuildingId,
        upgrade: Option<BuildingId>,
        upgrading: Option<u32>,
    },
    /// Новая постройка в стройке (занимает следующий слот), процент.
    Constructing {
        building: BuildingId,
        pct: u32,
    },
}

/// Улучшение постройки `b` (`override` в таблицах), если оно есть.
pub fn upgrade_of(t: &SimTables, b: BuildingId) -> Option<BuildingId> {
    t.buildings.iter().position(|d| d.upgrade_of == Some(b))
}

/// Процент стройки (как в оригинале — вниз, «1%» с первого молота).
pub fn pct(progress: i64, total: i64) -> u32 {
    if total <= 0 {
        return 100;
    }
    ((progress.max(0) * 100) / total).clamp(0, 100) as u32
}

/// Раскладка 18 слотов: готовые — по порядку постройки, новая стройка — в следующем свободном,
/// улучшение — на месте предшественника.
pub fn slots(t: &SimTables, town: &Town) -> Vec<SlotView> {
    let mut out: Vec<SlotView> = town
        .built
        .iter()
        .take(TOWN_SLOTS)
        .map(|&b| SlotView::Built {
            building: b,
            upgrade: upgrade_of(t, b),
            upgrading: None,
        })
        .collect();
    if let Some(c) = &town.construction {
        let def = &t.buildings[c.building];
        let p = pct(c.progress, def.cost_workers);
        let on_prev = def.upgrade_of.and_then(|prev| {
            out.iter()
                .position(|s| matches!(s, SlotView::Built { building, .. } if *building == prev))
        });
        match on_prev {
            Some(i) => {
                if let SlotView::Built { upgrading, .. } = &mut out[i] {
                    *upgrading = Some(p);
                }
            }
            None if out.len() < TOWN_SLOTS => out.push(SlotView::Constructing {
                building: c.building,
                pct: p,
            }),
            None => {}
        }
    }
    out.resize(TOWN_SLOTS, SlotView::Empty);
    out
}

// ---------------------------------------------------------------------------------------------
// Попап «Доступные улучшения»
// ---------------------------------------------------------------------------------------------

/// Вкладки попапа слева направо: военные (`ui_group = 2`), гражданские (0), развитые (1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Tab {
    Military,
    #[default]
    Civil,
    Advanced,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Military, Tab::Civil, Tab::Advanced];

    pub fn ui_group(self) -> u32 {
        match self {
            Tab::Military => 2,
            Tab::Civil => 0,
            Tab::Advanced => 1,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    /// Подсказка вкладки (в данных 1.05 строк нет — свои).
    pub fn title(self) -> &'static str {
        match self {
            Tab::Military => "Военные постройки",
            Tab::Civil => "Хозяйство и торговля",
            Tab::Advanced => "Развитые постройки",
        }
    }
}

/// 20 ячеек вкладки: `ui_index` → постройка. Улучшения в попап не входят (строятся кнопкой на слоте
/// предшественника). Церковь и мечеть делят ячейку 0/7 — выбирается по вере.
pub fn popup_cells(t: &SimTables, tab: Tab, faith: Faith) -> [Option<BuildingId>; popup::CELLS] {
    let mut cells = [None; popup::CELLS];
    for (b, d) in t.buildings.iter().enumerate() {
        if d.upgrade_of.is_some() || d.ui_group != tab.ui_group() {
            continue;
        }
        let i = d.ui_index as usize;
        if i >= popup::CELLS {
            continue;
        }
        let fits = |x: BuildingId| {
            t.buildings[x]
                .religion
                .as_ref()
                .is_none_or(|r| r.contains(&faith))
        };
        match cells[i] {
            Some(prev) if fits(prev) || !fits(b) => {}
            _ => cells[i] = Some(b),
        }
    }
    cells
}

/// Вид ячейки попапа / кнопки улучшения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellLook {
    /// Построена или заменена улучшением — ячейка пустая.
    Hidden,
    Normal,
    Building,
    Locked,
    Poor,
    Never,
}

impl CellLook {
    pub fn frame(self) -> Option<u32> {
        match self {
            CellLook::Hidden => None,
            CellLook::Normal => Some(FRAME_NORMAL),
            CellLook::Building => Some(FRAME_BUILDING),
            CellLook::Locked => Some(FRAME_LOCKED),
            CellLook::Poor => Some(FRAME_POOR),
            CellLook::Never => Some(FRAME_NEVER),
        }
    }

    pub fn clickable(self) -> bool {
        self == CellLook::Normal
    }
}

/// Вид по доступности: занятость стройкой и нехватка золота затемняют доступное (кадр 3).
pub fn cell_look(a: &Availability, busy: bool, affordable: bool) -> CellLook {
    match a {
        Availability::Built | Availability::Upgraded => CellLook::Hidden,
        Availability::UnderConstruction => CellLook::Building,
        Availability::Never(_) => CellLook::Never,
        Availability::Locked(_) => CellLook::Locked,
        // Q5b: ядро само говорит «занято / нет золота» (`SimWorld::build_availability`)
        Availability::Blocked(_) => CellLook::Poor,
        Availability::Available if busy || !affordable => CellLook::Poor,
        Availability::Available => CellLook::Normal,
    }
}

// ---------------------------------------------------------------------------------------------
// Подсказки
// ---------------------------------------------------------------------------------------------

/// Значки строки (`ui/town/symbols.png`, 18×16, по порядку кадров).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sym {
    Gold,
    Food,
    Workers,
    Books,
    PietyCatholic,
    PietyOrthodox,
    PietyMuslim,
    PietyPagan,
    People,
    Star,
}

impl Sym {
    pub fn frame(self) -> u32 {
        self as u32
    }

    pub fn piety(f: Faith) -> Sym {
        match f {
            Faith::Catholic => Sym::PietyCatholic,
            Faith::Orthodox => Sym::PietyOrthodox,
            Faith::Muslim => Sym::PietyMuslim,
            Faith::Pagan => Sym::PietyPagan,
        }
    }
}

/// Цвета подсказки (`rollbuildings.in2`: заголовок белый, описание 226,226,226, ошибка 226,100,100).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ink {
    Title,
    Text,
    Dim,
    Bad,
    Good,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seg {
    Text(String, Ink),
    Sym(Sym),
}

/// Строка подсказки: обычный текст (переносится) или строка со значками (одной строкой).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Plain(String, Ink),
    Rich(Vec<Seg>),
}

/// Иконка слева в подсказке.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipIcon {
    Building(BuildingId, u32),
    Feature(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tip {
    pub icon: Option<TipIcon>,
    pub title: Vec<Seg>,
    pub lines: Vec<Line>,
}

impl Tip {
    pub fn text(title: impl Into<String>, body: impl Into<String>) -> Tip {
        let body = body.into();
        Tip {
            icon: None,
            title: vec![Seg::Text(title.into(), Ink::Title)],
            lines: if body.is_empty() {
                vec![]
            } else {
                vec![Line::Plain(body, Ink::Text)]
            },
        }
    }

    /// Весь текст подряд (для тестов и логов).
    pub fn plain(&self) -> String {
        let seg = |s: &Seg| match s {
            Seg::Text(t, _) => t.clone(),
            Seg::Sym(s) => format!("[{s:?}]"),
        };
        let mut out: String = self.title.iter().map(seg).collect();
        for l in &self.lines {
            out.push('\n');
            match l {
                Line::Plain(t, _) => out.push_str(t),
                Line::Rich(v) => out.extend(v.iter().map(seg)),
            }
        }
        out
    }
}

/// Убирает разметку выделения строк 1.05 (`%1текст%`).
pub fn strip_markup(s: &str) -> String {
    s.replace("%1", "").replace('%', "")
}

/// `%+d` / `%d` в шаблоне → число.
pub fn fmt_int(template: &str, v: i64) -> String {
    template
        .replace("%+d", &format!("{v:+}"))
        .replace("%d", &v.to_string())
}

/// «+1[золото] +2[еда]…» — ненулевые части выхода.
pub fn yield_segs(y: &Yield, faith: Faith, signed: bool) -> Vec<Seg> {
    let mut out = Vec::new();
    for (v, s) in [
        (y.gold, Sym::Gold),
        (y.food, Sym::Food),
        (y.workers, Sym::Workers),
        (y.piety, Sym::piety(faith)),
        (y.books, Sym::Books),
    ] {
        if v == 0 {
            continue;
        }
        if !out.is_empty() {
            out.push(Seg::Text(" ".into(), Ink::Text));
        }
        let n = if signed {
            format!("{v:+}")
        } else {
            v.to_string()
        };
        out.push(Seg::Text(n, Ink::Text));
        out.push(Seg::Sym(s));
    }
    out
}

/// Ключ строки места действия бонуса (`ui_help;<key>`).
fn site_key(s: BonusSite) -> &'static str {
    match s {
        BonusSite::Town => "ui_help;base_bonus",
        BonusSite::Villages => "ui_help;villages_bonus",
        BonusSite::Farms => "ui_help;farms_bonus",
        BonusSite::Monasteries => "ui_help;monasteries_bonus",
        BonusSite::Coastal => "ui_help;harbours_bonus",
        BonusSite::AllRural => "ui_help;zones_bonus",
    }
}

/// Цена «(500[зол.], 200[молоты])»; золото красным, если не хватает.
pub fn cost_segs(gold: i64, workers: Option<i64>, treasury: i64) -> Vec<Seg> {
    let mut v = vec![
        Seg::Text(" (".into(), Ink::Title),
        Seg::Text(
            gold.to_string(),
            if gold > treasury {
                Ink::Bad
            } else {
                Ink::Title
            },
        ),
        Seg::Sym(Sym::Gold),
    ];
    if let Some(w) = workers {
        v.push(Seg::Text(", ".into(), Ink::Title));
        v.push(Seg::Text(w.to_string(), Ink::Title));
        v.push(Seg::Sym(Sym::Workers));
    }
    v.push(Seg::Text(")".into(), Ink::Title));
    v
}

/// Всё, что нужно подсказке о постройке помимо таблиц.
pub struct TipCtx<'a> {
    pub ru: &'a dyn Fn(&str) -> String,
    /// Описание постройки (`buildings.json description`).
    pub describe: &'a dyn Fn(BuildingId) -> Option<String>,
    /// EN-имя (словарь `names_en_ru`).
    pub en: &'a dyn Fn(BuildingId) -> Option<String>,
    pub faith: Faith,
    pub treasury: i64,
}

/// Причина замка по-русски.
pub fn lock_text(t: &SimTables, l: &Lock) -> String {
    match l {
        Lock::CastleLevel(n) => format!("замок {n}-го уровня"),
        Lock::Building(b) => t.buildings[*b].name.clone(),
        Lock::Feature(f) => t
            .feature_names
            .get(*f as usize)
            .cloned()
            .unwrap_or_else(|| f.id().into()),
        Lock::Religion => "другая вера".into(),
        Lock::SlotsFull => "нет свободной ячейки".into(),
        Lock::WonderCap => "в Европе уже 5 таких зданий".into(),
        Lock::Busy => "уже идёт стройка".into(),
        Lock::NoGold => "не хватает золота".into(),
    }
}

fn faith_ru(f: Faith) -> &'static str {
    match f {
        Faith::Catholic => "католичество",
        Faith::Orthodox => "православие",
        Faith::Muslim => "ислам",
        Faith::Pagan => "язычество",
    }
}

/// Строки «Требует / Производит / Бонус / Заменяет» и причины, почему нельзя.
pub fn building_lines(
    t: &SimTables,
    b: BuildingId,
    avail: Option<&Availability>,
    cx: &TipCtx,
) -> Vec<Line> {
    let d = &t.buildings[b];
    let ru = cx.ru;
    let mut lines = Vec::new();
    if let Some(en) = (cx.en)(b).filter(|en| !en.is_empty()) {
        lines.push(Line::Plain(en, Ink::Dim));
    }
    if let Some(desc) = (cx.describe)(b).filter(|s| !s.is_empty()) {
        lines.push(Line::Plain(strip_markup(&desc), Ink::Text));
    }
    if let Some(prev) = d.upgrade_of {
        lines.push(Line::Plain(
            format!("Заменяет: {}", t.buildings[prev].name),
            Ink::Text,
        ));
    }
    // требования: все, недостающие — красным (в одной строке не раскрасить — две строки)
    let missing: Vec<Lock> = match avail {
        Some(Availability::Locked(l)) | Some(Availability::Never(l)) => l.clone(),
        _ => vec![],
    };
    let mut req: Vec<String> = Vec::new();
    if d.castle_level > 1 {
        req.push(format!("замок {}-го уровня", d.castle_level));
    }
    req.extend(d.requires.iter().map(|&r| t.buildings[r].name.clone()));
    req.extend(
        d.requires_features
            .iter()
            .map(|&f| lock_text(t, &Lock::Feature(f))),
    );
    if let Some(rel) = &d.religion {
        let v: Vec<&str> = rel.iter().map(|&f| faith_ru(f)).collect();
        req.push(v.join(" или "));
    }
    if !req.is_empty() {
        lines.push(Line::Plain(
            format!("{} {}", ru("ui_help;require"), req.join(", ")),
            Ink::Text,
        ));
    }
    if let Some(g) = d.produces {
        lines.push(Line::Plain(
            format!("{} {}", ru("ui_help;produce"), t.goods[g as usize].name),
            Ink::Text,
        ));
    }
    // бонусы: по строке на место действия, со значками
    let mut first = true;
    for site in BonusSite::ALL {
        let y = d.bonus_at(site);
        if y.is_zero() {
            continue;
        }
        let tail = ru(site_key(site)).replace("<bonus>", "");
        let mut segs = vec![Seg::Text(
            if first {
                "Бонус: ".to_string()
            } else {
                "            ".to_string()
            },
            Ink::Text,
        )];
        segs.extend(yield_segs(&y, cx.faith, true));
        segs.push(Seg::Text(tail.trim_end_matches(';').to_string(), Ink::Text));
        lines.push(Line::Rich(segs));
        first = false;
    }
    for (v, key) in [
        (d.happiness, "ui_help;happiness_bonus"),
        (d.food_storage, "ui_help;foodstorage_bonus"),
        (d.siege_defence, "ui_help;siegedefence_bonus"),
        (d.siege_attrition, "ui_help;attrition_bonus"),
    ] {
        if v != 0 {
            let s = fmt_int(&ru(key), v);
            lines.push(Line::Plain(
                s.trim_end_matches(';').to_string(),
                if key.contains("happiness") && v < 0 {
                    Ink::Bad
                } else {
                    Ink::Good
                },
            ));
        }
    }
    match avail {
        Some(Availability::Never(_)) => lines.push(Line::Plain(
            format!(
                "Здесь не построить: нет {}.",
                missing
                    .iter()
                    .map(|l| lock_text(t, l))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Ink::Bad,
        )),
        Some(Availability::Locked(_)) => lines.push(Line::Plain(
            format!(
                "Пока нельзя: нужно {}.",
                missing
                    .iter()
                    .map(|l| lock_text(t, l))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Ink::Bad,
        )),
        _ => {}
    }
    lines
}

/// Подсказка ячейки попапа / кнопки улучшения: «Казармы (500[зол.], 200[мол.])» + строки.
pub fn build_tip(
    t: &SimTables,
    b: BuildingId,
    avail: &Availability,
    busy: Option<BuildingId>,
    prefix: &str,
    cx: &TipCtx,
) -> Tip {
    let d = &t.buildings[b];
    let mut title = vec![Seg::Text(format!("{prefix}{}", d.name), Ink::Title)];
    title.extend(cost_segs(d.cost_gold, Some(d.cost_workers), cx.treasury));
    let mut lines = building_lines(t, b, Some(avail), cx);
    if let Availability::Blocked(locks) = avail {
        for l in locks {
            lines.push(Line::Plain(
                match (l, busy) {
                    (Lock::Busy, Some(cur)) => {
                        format!("Сейчас строится: {}.", t.buildings[cur].name)
                    }
                    (Lock::NoGold, _) => format!("Не хватает золота: нужно {}.", d.cost_gold),
                    (other, _) => format!("Сейчас нельзя: {}.", lock_text(t, other)),
                },
                Ink::Bad,
            ));
        }
    } else if matches!(avail, Availability::Available) {
        if let Some(cur) = busy {
            lines.push(Line::Plain(
                format!("Сейчас строится: {}.", t.buildings[cur].name),
                Ink::Bad,
            ));
        } else if d.cost_gold > cx.treasury {
            lines.push(Line::Plain(
                format!("Не хватает золота: нужно {}.", d.cost_gold),
                Ink::Bad,
            ));
        }
    }
    let look = cell_look(avail, busy.is_some(), d.cost_gold <= cx.treasury);
    Tip {
        icon: look.frame().map(|f| TipIcon::Building(b, f)),
        title,
        lines,
    }
}

// ---------------------------------------------------------------------------------------------
// Панель настроений
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoodItem {
    pub label: String,
    pub value: i64,
    /// Ключ описания (`happiness;wndtxt0101_desc`), если есть.
    pub desc: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoodGroup {
    /// `01`…`07` (`happiness;parenttxtNN`).
    pub key: &'static str,
    /// Иконка `ui/town/hap_*.png`.
    pub icon: &'static str,
    pub total: i64,
    pub items: Vec<MoodItem>,
}

/// Иконка группы «Религия» по состоянию веры державы.
pub fn religion_icon(r: ReligionState) -> &'static str {
    match r {
        ReligionState::Catholic => "hap_religion_c",
        ReligionState::CatholicExcommunicated => "hap_religion_ce",
        ReligionState::OrthodoxDependent => "hap_religion_od",
        ReligionState::OrthodoxIndependent => "hap_religion_oi",
        ReligionState::Muslim => "hap_religion_m",
        ReligionState::Pagan => "hap_religion_p",
    }
}

/// 13 факторов `hconst` по семи группам окна (сверху вниз — как в 1.05: держава, династия, мятежники,
/// городские здания, религия, налоги, войны). Подстроки — только ненулевые.
/// `dynasty` — пять событий династии державы (`KingdomMood::dynasty`), `buildings` — постройки города
/// со своим вкладом в настроение (имя, значение).
pub fn mood_groups(
    h: &Happiness,
    dynasty: [i64; 5],
    famous: &[i64],
    buildings: &[(String, i64)],
    religion: ReligionState,
    ru: &dyn Fn(&str) -> String,
) -> Vec<MoodGroup> {
    let item = |key: &str, value: i64| MoodItem {
        label: ru(&format!("happiness;wndtxt{key}")),
        value,
        desc: Some(format!("happiness;wndtxt{key}_desc")),
    };
    let keep =
        |v: Vec<MoodItem>| -> Vec<MoodItem> { v.into_iter().filter(|i| i.value != 0).collect() };
    let mut town: Vec<MoodItem> = buildings
        .iter()
        .map(|(n, v)| MoodItem {
            label: n.clone(),
            value: *v,
            desc: None,
        })
        .collect();
    town.push(MoodItem {
        label: "Празднества".into(),
        value: h.festivals,
        desc: None,
    });
    town.push(MoodItem {
        label: "Наместник".into(),
        value: h.governor,
        desc: None,
    });
    vec![
        MoodGroup {
            key: "07",
            icon: "hap_kingdom",
            total: h.power,
            items: keep(vec![item("0701", h.power)]),
        },
        MoodGroup {
            key: "06",
            icon: "hap_dynasty",
            total: h.dynasty,
            items: keep(
                (0..5)
                    .map(|i| item(&format!("060{}", i + 1), dynasty[i]))
                    .collect(),
            ),
        },
        MoodGroup {
            key: "05",
            icon: "hap_rebels",
            total: h.famous_rebels + h.remedy,
            // Q5b: строка на армию знаменитых бунтарей (exe 0x3c) + средство от беспорядков
            items: keep(
                famous
                    .iter()
                    .map(|&v| item("0501", v))
                    .chain([MoodItem {
                        label: "Средство от беспорядков".into(),
                        value: h.remedy,
                        desc: None,
                    }])
                    .collect(),
            ),
        },
        MoodGroup {
            key: "04",
            icon: "hap_townimp",
            total: h.buildings + h.festivals + h.governor,
            items: keep(town),
        },
        MoodGroup {
            key: "03",
            icon: religion_icon(religion),
            total: h.other_religion + h.converting,
            items: keep(vec![
                item("0301", h.other_religion),
                item("0302", h.converting),
            ]),
        },
        MoodGroup {
            key: "02",
            icon: "hap_taxes",
            total: h.tax + h.war_tax,
            items: keep(vec![item("0201", h.tax), item("0202", h.war_tax)]),
        },
        MoodGroup {
            key: "01",
            icon: "hap_wars",
            total: h.war_exhaustion + h.plunder + h.battles + h.nostalgia,
            items: keep(vec![
                item("0101", h.war_exhaustion),
                item("0102", h.plunder),
                item("0103", h.battles),
                item("0104", h.nostalgia),
            ]),
        },
    ]
}

// ---------------------------------------------------------------------------------------------
// Прочее
// ---------------------------------------------------------------------------------------------

/// Ключ профессии в `names_en_ru knight_professions`.
pub fn profession_key(p: Profession) -> &'static str {
    match p {
        Profession::Marshal => "marshal",
        Profession::Merchant => "trader",
        Profession::Cleric => "cleric",
        Profession::Landlord => "farmer",
        Profession::Builder => "builder",
        Profession::Spy => "spy",
    }
}

/// Может ли рыцарь быть наместником (полководцы и шпионы — нет; правило Q9).
pub fn can_govern(p: Profession) -> bool {
    !matches!(p, Profession::Marshal | Profession::Spy)
}

/// «Мажордом ★★» — подпись рыцаря, пока у двора нет имён (Q9).
pub fn knight_label(profession_ru: &str, stars: u8) -> String {
    let mut s = String::new();
    let mut chars = profession_ru.chars();
    if let Some(c) = chars.next() {
        s.extend(c.to_uppercase());
        s.push_str(chars.as_str());
    }
    if stars > 0 {
        s.push(' ');
        s.push_str(&"★".repeat(stars as usize));
    }
    s
}

/// Ключ RU-имени зоны: деревни/хозяйства/гавани/монастыри — `zone_village`, промыслы — `obj_zone`.
pub fn zone_key(kind: &str) -> String {
    match kind {
        "village" | "farm" | "harbor" | "monastery" => format!("zone_village;{kind}"),
        k => format!("obj_zone;{k}"),
    }
}

/// RU-сообщение об ошибке действия ядра.
pub fn action_error_ru(e: &crate::sim::ActionError) -> String {
    use crate::sim::ActionError as E;
    match e {
        E::NoGold { need } => format!("Не хватает золота: нужно {need}."),
        E::NoFood { need } => format!("Не хватает продовольствия на складе: нужно {need}."),
        E::Busy => "В городе уже идёт стройка.".into(),
        E::Unavailable(_) => "Сейчас это здание построить нельзя.".into(),
        E::MaxLevel => "Город достиг высшего уровня.".into(),
        E::NotOwner => "Это не ваша провинция.".into(),
        E::NoProvince => "Нет такой провинции.".into(),
        E::NothingToDo => "Нечего делать: стройки нет.".into(),
        E::NoKnight => "Этого рыцаря нет при дворе.".into(),
        E::WrongProfession => "Полководец и шпион не могут быть наместниками.".into(),
        E::NeedBuilding(_) => "Нужна постройка: таверна.".into(),
        E::NoManualUpgrade => "Город растёт сам по мере построек.".into(),
        other => format!("Нельзя: {other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::defs::{DefNode, decode_text};
    use crate::sim::tables::SimSources;
    use crate::sim::town::Construction;

    fn tables() -> SimTables {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/web/assets/data/");
        let b: Vec<Vec<u8>> = SimSources::FILES
            .iter()
            .map(|f| std::fs::read(format!("{dir}{f}")).unwrap())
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
        .unwrap()
    }

    fn layout(name: &str) -> DefNode {
        let p = format!(
            "{}/web/assets/ui/{}/{name}.in2",
            env!("CARGO_MANIFEST_DIR"),
            if name == "buildings" {
                "screens"
            } else {
                "town"
            }
        );
        DefNode::parse(&decode_text(&std::fs::read(p).unwrap()))
    }

    /// Первая секция с именем `name` где угодно ниже `n` (в .in2 `[window]` то закрыт, то нет).
    fn find<'a>(n: &'a DefNode, name: &str) -> Option<&'a DefNode> {
        if n.name.eq_ignore_ascii_case(name) {
            return Some(n);
        }
        n.children.iter().find_map(|c| find(c, name))
    }

    fn rect(n: &DefNode, path: &[&str]) -> IRect {
        let mut cur = n;
        for p in path {
            cur = find(cur, p).unwrap_or_else(|| panic!("нет [{p}]"));
        }
        let v = cur.ints("wndrectwh").unwrap();
        IRect::new(v[0], v[1], v[2], v[3])
    }

    /// Константы геометрии совпадают с раскладками 1.05.
    #[test]
    fn geometry_matches_in2() {
        let b = layout("buildings");
        let w = find(&b, "window").unwrap();
        assert_eq!(rect(&b, &["title"]), TITLE);
        let bld = rect(&b, &["building"]);
        let (dx, dy) = (w.ints("Blddx").unwrap()[0], w.ints("Blddy").unwrap()[0]);
        assert_eq!(slot_rect(0), bld);
        assert_eq!(slot_rect(4), bld.offset(bld.w + dx, bld.h + dy));
        assert_eq!(
            w.ints("Bldrows").unwrap()[0] * w.ints("Bldcols").unwrap()[0],
            TOWN_SLOTS as i32
        );
        let a = rect(&b, &["asset"]);
        assert_eq!(feature_rect(0), a);
        assert_eq!(feature_rect(1).x, a.x + a.w + w.ints("Assdx").unwrap()[0]);
        assert_eq!(
            rect(&b, &["building", "upgrade"]).offset(bld.x, bld.y),
            slot_upgrade(0)
        );
        assert_eq!(
            rect(&b, &["building", "percentage"]).offset(bld.x, bld.y),
            slot_percent(0)
        );
        let pi = rect(&b, &["progress_icons"]);
        assert_eq!(pi, progress::PANEL);
        assert_eq!(
            rect(&b, &["progress_icons", "child_0"]).offset(0, pi.y),
            progress::ICON.offset(0, 0)
        );
        assert_eq!(
            rect(&b, &["progress_icons", "building_name"]).offset(0, pi.y),
            progress::NAME
        );
        assert_eq!(rect(&b, &["cancel"]).x, progress::CANCEL.x);
        assert_eq!(rect(&b, &["buy"]), progress::BUY);

        let e = layout("elui");
        let ew = find(&e, "window").unwrap();
        assert_eq!(rect(&e, &["window"]), popup::RECT);
        assert_eq!(rect(&e, &["child_10"]), popup::cell(0));
        let (dx, dy) = (ew.ints("Blddx").unwrap()[0], ew.ints("Blddy").unwrap()[0]);
        assert_eq!(popup::cell(6), popup::cell(0).offset(66 + dx, 41 + dy));
        for (i, g) in ["group1", "group2", "group3"].iter().enumerate() {
            assert_eq!(rect(&e, &[g]), popup::TABS[i]);
        }

        let h = layout("happiness");
        assert_eq!(rect(&h, &["revoltriskcaption"]), mood::RISK_CAPTION);
        assert_eq!(rect(&h, &["revoltriskperc"]), mood::RISK_PERC);
    }

    #[test]
    fn popup_has_every_non_upgrade_building_once() {
        let t = tables();
        for faith in [Faith::Catholic, Faith::Muslim] {
            let mut seen = vec![];
            for tab in Tab::ALL {
                seen.extend(popup_cells(&t, tab, faith).into_iter().flatten());
            }
            let roots = t
                .buildings
                .iter()
                .filter(|d| d.upgrade_of.is_none())
                .count();
            // церковь и мечеть — одна ячейка
            assert_eq!(seen.len(), roots - 1, "{faith:?}");
            let shared = popup_cells(&t, Tab::Civil, faith)[7].unwrap();
            let want = if faith == Faith::Muslim {
                "mosque"
            } else {
                "church"
            };
            assert_eq!(t.buildings[shared].id, want);
        }
        // казармы — военные
        let barracks = t.b("training grounds");
        assert!(popup_cells(&t, Tab::Military, Faith::Catholic).contains(&Some(barracks)));
    }

    #[test]
    fn slots_place_construction_and_upgrades() {
        let t = tables();
        let mut town = Town::new(4);
        let (watch, palisade) = (t.b("town watch"), t.b("palisade"));
        town.built = vec![watch, palisade];
        town.construction = Some(Construction {
            building: t.b("training grounds"),
            progress: 2,
        });
        let s = slots(&t, &town);
        assert_eq!(s.len(), TOWN_SLOTS);
        assert!(
            matches!(s[1], SlotView::Built { building, upgrade: Some(u), upgrading: None }
            if building == palisade && t.buildings[u].id == "stone wall")
        );
        // 2 из 200 молотов → 1%
        assert_eq!(
            s[2],
            SlotView::Constructing {
                building: t.b("training grounds"),
                pct: 1
            }
        );
        assert_eq!(s[3], SlotView::Empty);
        // улучшение идёт на месте частокола и слота не занимает
        town.construction = Some(Construction {
            building: t.b("stone wall"),
            progress: 750,
        });
        let s = slots(&t, &town);
        assert!(matches!(
            s[1],
            SlotView::Built {
                upgrading: Some(50),
                ..
            }
        ));
        assert_eq!(s[2], SlotView::Empty);
    }

    /// Атласы `ui/town/buildings*.png` собраны в порядке `buildings.json` — это и есть `BuildingId`.
    #[test]
    fn atlas_order_is_building_id() {
        let t = tables();
        let p = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/docs/data/json-full/buildings.json"
        );
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
        let ids: Vec<&str> = v["buildings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["id"].as_str().unwrap())
            .collect();
        let ours: Vec<&str> = t.buildings.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ours);
        assert!(ids.len() <= 17 * 4, "атлас 17×4");
    }

    #[test]
    fn looks_and_frames() {
        assert_eq!(
            cell_look(&Availability::Available, false, true),
            CellLook::Normal
        );
        assert_eq!(
            cell_look(&Availability::Available, true, true),
            CellLook::Poor
        );
        assert_eq!(
            cell_look(&Availability::Available, false, false),
            CellLook::Poor
        );
        assert_eq!(cell_look(&Availability::Built, false, true).frame(), None);
        assert_eq!(
            cell_look(&Availability::Never(vec![]), false, true).frame(),
            Some(4)
        );
        assert_eq!(
            cell_look(&Availability::Locked(vec![]), false, true).frame(),
            Some(2)
        );
        assert_eq!(
            cell_look(&Availability::UnderConstruction, false, true).frame(),
            Some(1)
        );
    }

    #[test]
    fn tooltip_texts() {
        let t = tables();
        let ru = |k: &str| match k {
            "ui_help;require" => "Требует:".to_string(),
            "ui_help;produce" => "Производит:".to_string(),
            "ui_help;base_bonus" => "<bonus> в городе;".to_string(),
            "ui_help;happiness_bonus" => "%+d к уровню настроений в провинции;".to_string(),
            k => k.to_string(),
        };
        let cx = TipCtx {
            ru: &ru,
            describe: &|_| Some("Описание %1важное%.".into()),
            en: &|_| Some("Barracks".into()),
            faith: Faith::Catholic,
            treasury: 300,
        };
        let b = t.b("training grounds");
        let tip = build_tip(&t, b, &Availability::Available, None, "", &cx);
        let s = tip.plain();
        assert!(s.starts_with("Казармы (500[Gold], 200[Workers])"), "{s}");
        assert!(s.contains("Описание важное."), "{s}");
        assert!(s.contains("Не хватает золота"), "{s}");
        // золото красным
        assert!(tip.title.contains(&Seg::Text("500".into(), Ink::Bad)));
        assert_eq!(tip.icon, Some(TipIcon::Building(b, FRAME_POOR)));
        // таверна: +настроение
        let inn = t.b("inn");
        let s = build_tip(
            &t,
            inn,
            &Availability::Locked(vec![Lock::CastleLevel(2)]),
            None,
            "",
            &cx,
        )
        .plain();
        assert!(s.contains("к уровню настроений"), "{s}");
        assert!(s.contains("Пока нельзя: нужно замок 2-го уровня."), "{s}");
        assert_eq!(fmt_int("%+d к обороне;", 3), "+3 к обороне;");
        assert_eq!(
            strip_markup("построить %1рыбную лавку%."),
            "построить рыбную лавку."
        );
    }

    #[test]
    fn mood_rows() {
        let h = Happiness {
            tax: -3,
            power: 2,
            buildings: 1,
            governor: 1,
            war_exhaustion: -2,
            ..Default::default()
        };
        let ru = |k: &str| k.to_string();
        let h = Happiness {
            famous_rebels: -6,
            remedy: 5,
            ..h
        };
        let g = mood_groups(
            &h,
            [0, 0, 0, 0, 4],
            &[-1, -5],
            &[("Таверна".into(), 1)],
            ReligionState::Catholic,
            &ru,
        );
        let keys: Vec<&str> = g.iter().map(|g| g.key).collect();
        assert_eq!(keys, ["07", "06", "05", "04", "03", "02", "01"]);
        assert_eq!(g[0].total, 2);
        assert_eq!(g[1].items[0].label, "happiness;wndtxt0605");
        assert_eq!(g[3].total, 2);
        assert_eq!(g[3].items.len(), 2); // таверна + наместник (празднеств нет)
        assert_eq!(g[5].total, -3);
        assert_eq!(g[6].items.len(), 1);
        assert_eq!(g[4].icon, "hap_religion_c");
        // Q5b: группа «Мятежники» — по строке на знаменитого бунтаря + средство от беспорядков
        assert_eq!(g[2].total, -1);
        assert_eq!(g[2].items.len(), 3);
        assert_eq!(g[2].items[0].label, "happiness;wndtxt0501");
        assert_eq!(g[2].items[1].value, -5);
        assert_eq!(g[2].items[2].value, 5);
    }

    #[test]
    fn blocked_cells_and_tips() {
        let t = tables();
        let b = t.b("granary");
        let blocked = Availability::Blocked(vec![Lock::Busy, Lock::NoGold]);
        assert_eq!(cell_look(&blocked, false, true), CellLook::Poor);
        let ru = |k: &str| k.to_string();
        let cx = TipCtx {
            ru: &ru,
            describe: &|_| None,
            en: &|_| None,
            faith: Faith::Catholic,
            treasury: 0,
        };
        let s = build_tip(&t, b, &blocked, Some(t.b("inn")), "", &cx).plain();
        assert!(s.contains("Сейчас строится: Таверна."), "{s}");
        assert!(s.contains("Не хватает золота"), "{s}");
    }

    #[test]
    fn knights_and_zones() {
        assert_eq!(knight_label("мажордом", 2), "Мажордом ★★");
        assert!(!can_govern(Profession::Marshal));
        assert!(can_govern(Profession::Landlord));
        assert_eq!(zone_key("farm"), "zone_village;farm");
        assert_eq!(zone_key("quarry"), "obj_zone;quarry");
    }
}
