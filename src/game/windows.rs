//! Наполнение окон данными партии. Геометрия — из раскладок `.in2` (прямоугольники контролов),
//! где контролов нет (окно собрано на чужом фоне) — свои отступы по фону.
//! Всё, что ещё не реализовано, помечено номером задачи очереди (Q5, Q6, Q9, Q23).

use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::load::{GameData, Session};
use super::text::{Align, BitmapText, Fonts};
use super::ui::WinKind;
use crate::data::world::{AtlasGrid, Kingdom, Person, PersonSkill, ProvinceInfo};

const INK: Color = Color::srgb(59.0 / 255.0, 54.0 / 255.0, 24.0 / 255.0);
const DIM: Color = Color::srgb(0.35, 0.31, 0.22);
const LIGHT: Color = Color::srgb(230.0 / 255.0, 220.0 / 255.0, 190.0 / 255.0);
const STONE_DIM: Color = Color::srgb(0.70, 0.70, 0.70);
/// `textdisabled = 230,230,200` строк навыков в Royal_family.in2.
const SKILL: Color = Color::srgb(230.0 / 255.0, 230.0 / 255.0, 200.0 / 255.0);

struct Pen<'a, 'w, 's> {
    c: &'a mut Commands<'w, 's>,
    parent: Entity,
    fonts: &'a Fonts,
    shields: Handle<Image>,
    grid: AtlasGrid,
}

impl Pen<'_, '_, '_> {
    /// Текст в бокс шириной `w` от (x, y) окна; возвращает y под последней строкой.
    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        text: impl Into<String>,
        font: &str,
        color: Color,
        align: Align,
    ) -> f32 {
        let text = text.into();
        let lines = self
            .fonts
            .get(font)
            .map_or(1, |f| f.font.wrap(&text, w).len());
        let h = self.fonts.height(font);
        self.c.spawn((
            ChildOf(self.parent),
            BitmapText::new(text, font)
                .color(color)
                .align(align)
                .width(w),
            Transform::from_xyz(x.round(), -y.round(), 0.1),
        ));
        y + lines as f32 * h
    }

    #[allow(clippy::too_many_arguments)]
    fn shadowed(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        text: impl Into<String>,
        font: &str,
        color: Color,
        align: Align,
    ) -> f32 {
        let text = text.into();
        let h = self.fonts.height(font);
        let lines = self
            .fonts
            .get(font)
            .map_or(1, |f| f.font.wrap(&text, w).len());
        self.c.spawn((
            ChildOf(self.parent),
            BitmapText::new(text, font)
                .color(color)
                .shadow(Color::srgba(0.0, 0.0, 0.0, 0.85))
                .align(align)
                .width(w),
            Transform::from_xyz(x.round(), -y.round(), 0.1),
        ));
        y + lines as f32 * h
    }

    /// Большой герб (57×80) государства.
    fn shield(&mut self, k: &Kingdom, x: f32, y: f32) {
        let g = self.grid;
        let (col, row) = (k.shield as u32 % g.cols, k.shield as u32 / g.cols);
        let (cw, ch) = (g.cell[0] as f32, g.cell[1] as f32);
        self.c.spawn((
            ChildOf(self.parent),
            Sprite {
                image: self.shields.clone(),
                rect: Some(Rect::new(
                    col as f32 * cw,
                    row as f32 * ch,
                    (col + 1) as f32 * cw,
                    (row + 1) as f32 * ch,
                )),
                ..default()
            },
            Anchor::TOP_LEFT,
            Transform::from_xyz(x, -y, 0.1),
        ));
    }

    fn swatch(&mut self, x: f32, y: f32, size: Vec2, rgb: [u8; 3]) {
        for (off, c, s) in [
            (Vec2::ZERO, Color::BLACK, size),
            (
                Vec2::ONE,
                Color::srgb_u8(rgb[0], rgb[1], rgb[2]),
                size - 2.0,
            ),
        ] {
            self.c.spawn((
                ChildOf(self.parent),
                Sprite::from_color(c, s),
                Anchor::TOP_LEFT,
                Transform::from_xyz(x + off.x, -(y + off.y), 0.1),
            ));
        }
    }
}

/// RU-имя зоны промысла (`rural_areas` в realms.ini): в текстах игры их нет.
fn resource_zone_ru(zone: &str) -> String {
    match zone {
        "forest" => "Лес".into(),
        "quarry" => "Каменоломня".into(),
        "foundry" => "Литейная".into(),
        z => z.into(),
    }
}

fn climate_ru(c: Option<&str>) -> &'static str {
    match c {
        Some("snow") => "северный (снега)",
        Some("palms") => "южный (пальмы)",
        Some("desert") => "пустыня",
        _ => "умеренный",
    }
}

/// RU-имя навыка: в kings/*.txt навыки без суффикса `_m` словаря (и с другим написанием у двух).
fn skill_name(s: &PersonSkill, data: &GameData) -> String {
    let key = match s.skill.as_str() {
        "logistic" => "logistics",
        "engineer" => "engineering",
        k => k,
    };
    data.world
        .names
        .get("marshal_skills", &format!("{key}_m"))
        .or_else(|| data.world.names.get("king_skills", key))
        .map_or(s.skill.clone(), |n| n.ru.clone())
}

fn person_line(p: &Person, data: &GameData) -> String {
    let skills: Vec<String> = p
        .skills
        .iter()
        .map(|s| format!("{} {}", skill_name(s, data), s.level))
        .collect();
    if skills.is_empty() {
        p.name.clone()
    } else {
        format!("{} — {}", p.name, skills.join(", "))
    }
}

/// Пересобирает содержимое окна `kind` в контейнере `parent`.
pub fn fill(
    commands: &mut Commands,
    parent: Entity,
    kind: WinKind,
    data: &GameData,
    session: &Session,
    fonts: &Fonts,
    assets: &AssetServer,
) {
    let w = &data.world;
    let shields = assets
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
        .load("ui/shields_big.png");
    let mut pen = Pen {
        c: commands,
        parent,
        fonts,
        shields,
        grid: w.shield_atlas.big,
    };
    let setup = session.setup(w);
    let player = session.player.map(|i| &setup.kingdoms[i]);
    let selected: Option<&ProvinceInfo> = session.selected.and_then(|id| w.province(id));

    match kind {
        WinKind::Province => {
            let Some(p) = selected else { return };
            // заголовок — место [title] окна kingdom_info (-1,6,350,30 → x 122)
            pen.c.spawn((
                ChildOf(parent),
                BitmapText::new(&p.name.ru, "old_eng_14")
                    .color(Color::BLACK)
                    .shadow(Color::srgba_u8(180, 180, 180, 120))
                    .align(Align::Center)
                    .width(350.0),
                Transform::from_xyz(122.0, -10.0, 0.1),
            ));
            // тёмная полоса, где у kingdom_info вкладки
            pen.shadowed(
                5.0,
                47.0,
                584.0,
                format!("{} · провинция № {}", p.name.en, p.id),
                "tooltips",
                super::hud::HUD_GOLD,
                Align::Center,
            );
            let owner = setup.owner_of(p.id);
            let mut y = 96.0;
            let x = 104.0;
            if let Some(k) = owner {
                pen.shield(k, 30.0, 94.0);
                y = pen.text(
                    x,
                    y,
                    460.0,
                    format!("Владелец: {}", k.name.ru),
                    "mon_cor_18",
                    Color::BLACK,
                    Align::Left,
                );
                y = pen.text(x, y, 460.0, k.name.en.clone(), "arial_10", DIM, Align::Left) + 4.0;
                if let Some(s) = k.suzerain {
                    y = pen.text(
                        x,
                        y,
                        460.0,
                        format!("Вассал государства {}", setup.kingdoms[s].name.ru),
                        "mon_cor_14",
                        INK,
                        Align::Left,
                    );
                }
                if k.capital == Some(p.id) {
                    y = pen.text(
                        x,
                        y,
                        460.0,
                        "Столица государства",
                        "mon_cor_14",
                        INK,
                        Align::Left,
                    );
                }
                let mut faith = format!(
                    "Вера государства: {}",
                    data.ru(&format!("relig;{}", k.religion))
                );
                if let Some(r) = p.religion.as_deref().filter(|r| *r != k.religion) {
                    faith += &format!("; провинции: {}", data.ru(&format!("relig;{r}")));
                }
                y = pen.text(x, y, 460.0, faith, "mon_cor_14", INK, Align::Left);
            }
            y = y.max(184.0) + 6.0;
            let lx = 30.0;
            let town = p.town.clone().unwrap_or_else(|| "—".into());
            y = pen.text(
                lx,
                y,
                530.0,
                format!(
                    "Город: {town} · климат: {}",
                    climate_ru(p.climate.as_deref())
                ),
                "mon_cor_14",
                INK,
                Align::Left,
            );
            let men: u32 = p.garrison.iter().map(|s| s.count).sum();
            y = pen.text(
                lx,
                y,
                530.0,
                format!(
                    "Замок: уровень {} · гарнизон: отрядов {}, воинов {}",
                    p.castle_level,
                    p.garrison.len(),
                    men
                ),
                "mon_cor_14",
                INK,
                Align::Left,
            );
            // сельские зоны: деревни — RU-имена с диска (zone_village); у леса, каменоломни и литейной
            // строк в RU 1.05 нет (Texts/ui/Zone titles.txt знает только четыре вида) — свои имена
            let mut villages = Vec::new();
            let mut other = Vec::new();
            for (zone, n) in &p.rural {
                match w.texts.ru(&format!("zone_village;{zone}")) {
                    Some(ru) => villages.push(format!("{ru} ×{n}")),
                    None => other.push(format!("{} ×{n}", resource_zone_ru(zone))),
                }
            }
            if !villages.is_empty() {
                y = pen.text(
                    lx,
                    y + 4.0,
                    530.0,
                    format!("Поселения: {}", villages.join(", ")),
                    "mon_cor_14",
                    INK,
                    Align::Left,
                );
            }
            if !other.is_empty() {
                y = pen.text(
                    lx,
                    y,
                    530.0,
                    format!("Промыслы: {}", other.join(", ")),
                    "arial_10",
                    DIM,
                    Align::Left,
                );
            }
            let avail: Vec<&str> = w
                .buildings_for_castle_level(p.castle_level)
                .map(|b| b.name.as_str())
                .collect();
            let level_txt = if p.castle_level == 0 {
                "Замка нет (уровень 0): строить нечего".to_owned()
            } else {
                format!(
                    "Улучшения города при уровне замка {}: доступно {} — {}…",
                    p.castle_level,
                    avail.len(),
                    avail.iter().take(6).copied().collect::<Vec<_>>().join(", ")
                )
            };
            y = pen.text(
                lx,
                y + 4.0,
                530.0,
                level_txt,
                "mon_cor_14",
                INK,
                Align::Left,
            );
            pen.text(
                lx,
                y + 4.0,
                530.0,
                "Особенности провинции (ресурсы) в данных карты не заданы — их раскладывает движок при старте (Q23).",
                "arial_10",
                DIM,
                Align::Left,
            );
            pen.text(
                250.0,
                440.0,
                320.0,
                "B — окно города · Esc — закрыть",
                "arial_10",
                DIM,
                Align::Left,
            );
        }
        WinKind::Economy => {
            let Some(k) = player else { return };
            pen.shield(k, 40.0, 96.0);
            let x = 116.0;
            let mut y = pen.text(
                x,
                96.0,
                440.0,
                k.name.ru.clone(),
                "mon_cor_18",
                Color::BLACK,
                Align::Left,
            );
            y = pen.text(
                x,
                y,
                440.0,
                data.ru("main_game_toolbar;economy"),
                "arial_10",
                DIM,
                Align::Left,
            ) + 6.0;
            let cap = k
                .capital
                .and_then(|c| w.province(c))
                .map_or("—".to_owned(), |p| p.name.ru.clone());
            for line in [
                format!("Провинций: {}", k.provinces.len()),
                format!("Столица: {cap}"),
                format!("Вера: {}", data.ru(&format!("relig;{}", k.religion))),
                format!("Слава: {}", k.fame),
                format!("Эпоха: {}", setup.label.ru),
            ] {
                y = pen.text(x, y, 440.0, line, "mon_cor_14", INK, Align::Left);
            }
            pen.text(
                40.0,
                y + 20.0,
                520.0,
                "Доходы, налоги, книги и благочестие — вкладки окна появятся с экономикой (Q5).",
                "arial_10",
                DIM,
                Align::Left,
            );
        }
        WinKind::Overview => {
            let Some(k) = player else { return };
            pen.c.spawn((
                ChildOf(parent),
                BitmapText::new(
                    format!("{} — {}", data.ru("main_game_toolbar;realms"), k.name.ru),
                    "old_eng_14",
                )
                .color(Color::BLACK)
                .shadow(Color::srgba_u8(180, 180, 180, 120))
                .align(Align::Center)
                .width(500.0),
                Transform::from_xyz(47.0, -10.0, 0.1),
            ));
            let mut y = 92.0;
            for (i, id) in k.provinces.iter().enumerate() {
                let Some(p) = w.province(*id) else { continue };
                let cap = if k.capital == Some(*id) {
                    " (столица)"
                } else {
                    ""
                };
                let town = p
                    .town
                    .as_deref()
                    .map(|t| format!(", город {t}"))
                    .unwrap_or_default();
                pen.text(
                    36.0,
                    y,
                    24.0,
                    format!("{}.", i + 1),
                    "arial_10",
                    DIM,
                    Align::Right,
                );
                y = pen.text(
                    66.0,
                    y,
                    500.0,
                    format!("{}{cap} — замок {}{town}", p.name.ru, p.castle_level),
                    "mon_cor_14",
                    INK,
                    Align::Left,
                );
            }
        }
        WinKind::Dynasty => {
            let Some(k) = player else { return };
            let fam = k.family.clone().unwrap_or_default();
            let ru = |key: &str| data.ru(key);
            if let Some(king) = &fam.king {
                pen.shadowed(
                    240.0,
                    71.0,
                    200.0,
                    king.name.clone(),
                    "mon_cor_14",
                    LIGHT,
                    Align::Left,
                );
                pen.text(
                    240.0,
                    90.0,
                    200.0,
                    ru("titles;king"),
                    "arial_10",
                    STONE_DIM,
                    Align::Left,
                );
                pen.text(
                    240.0,
                    106.0,
                    200.0,
                    k.name.ru.clone(),
                    "arial_10",
                    STONE_DIM,
                    Align::Left,
                );
                // [king_skills] 240,148: строки [skill_N] через 15 px, шрифт notices, цвет 230,230,200;
                // три звезды [star_K] с x 70/83/96 (у длинного имени — сразу за ним), золотые по уровню
                let star = assets
                    .load_builder()
                    .with_settings(|s: &mut ImageLoaderSettings| {
                        s.sampler = ImageSampler::nearest()
                    })
                    .load("ui/star.png");
                for (i, s) in king.skills.iter().take(5).enumerate() {
                    let y = 148.0 + 15.0 * i as f32;
                    let name = skill_name(s, data);
                    let sx = 70f32.max(fonts.measure("notices", &name).ceil() + 4.0);
                    pen.text(240.0, y, 170.0, name, "notices", SKILL, Align::Left);
                    for k in 0..3u32 {
                        let frame = if k < s.level { 12.0 } else { 0.0 };
                        pen.c.spawn((
                            ChildOf(parent),
                            Sprite {
                                image: star.clone(),
                                rect: Some(Rect::new(0.0, frame, 13.0, frame + 12.0)),
                                ..default()
                            },
                            Anchor::TOP_LEFT,
                            Transform::from_xyz(240.0 + sx + 13.0 * k as f32, -(y + 2.0), 0.1),
                        ));
                    }
                }
            } else {
                pen.shadowed(
                    240.0,
                    71.0,
                    200.0,
                    "Король не задан в данных",
                    "mon_cor_14",
                    LIGHT,
                    Align::Left,
                );
            }
            if let Some(q) = &fam.queen {
                pen.shadowed(
                    587.0,
                    66.0,
                    200.0,
                    q.name.clone(),
                    "mon_cor_14",
                    LIGHT,
                    Align::Left,
                );
                pen.text(
                    587.0,
                    85.0,
                    200.0,
                    ru("titles;queen"),
                    "arial_10",
                    STONE_DIM,
                    Align::Left,
                );
            }
            for (i, p) in fam.princes.iter().take(3).enumerate() {
                let y = [349.0, 437.0, 522.0][i];
                pen.shadowed(
                    190.0,
                    y + 22.0,
                    250.0,
                    person_line(p, data),
                    "mon_cor_14",
                    LIGHT,
                    Align::Left,
                );
            }
            for (i, p) in fam.princesses.iter().take(3).enumerate() {
                let y = [353.0, 437.0, 521.0][i];
                pen.shadowed(
                    560.0,
                    y + 22.0,
                    250.0,
                    p.name.clone(),
                    "mon_cor_14",
                    LIGHT,
                    Align::Left,
                );
            }
            if k.family.is_none() {
                pen.shadowed(
                    240.0,
                    200.0,
                    380.0,
                    "Файла семьи для этого государства нет (Maps/Europe/kings)",
                    "arial_10",
                    LIGHT,
                    Align::Left,
                );
            }
        }
        WinKind::Advantages => {
            let mut adv: Vec<(&String, &crate::data::world::LocalName)> = w
                .names
                .categories
                .get("advantages")
                .map(|m| m.iter().collect())
                .unwrap_or_default();
            adv.sort_by(|a, b| a.0.cmp(b.0));
            let slots = [
                (47.0, 47.0),
                (245.0, 47.0),
                (442.0, 47.0),
                (636.0, 47.0),
                (833.0, 47.0),
                (47.0, 464.0),
                (243.0, 464.0),
                (439.0, 464.0),
                (637.0, 464.0),
                (831.0, 464.0),
            ];
            for ((x, y), (_, name)) in slots.iter().zip(adv) {
                pen.shadowed(
                    *x,
                    y + 226.0,
                    150.0,
                    name.ru.clone(),
                    "mon_cor_14",
                    LIGHT,
                    Align::Center,
                );
            }
            pen.text(
                360.0,
                309.0,
                300.0,
                data.ru("advantages_dlg;advantages_caption"),
                "mon_cor_18",
                Color::srgb_u8(80, 0, 0),
                Align::Center,
            );
            pen.text(360.0, 340.0, 300.0, "Преимущество даёт набор товаров и редкостей в провинциях державы. Учёт товаров — с экономикой (Q5).", "mon_cor_14", Color::BLACK, Align::Center);
        }
        WinKind::Ranking => {
            pen.text(
                73.0,
                40.0,
                350.0,
                data.ru("rankingdlg;territory"),
                "mon_cor_14",
                Color::srgb_u8(245, 245, 228),
                Align::Center,
            );
            let mut ks: Vec<&Kingdom> = setup.landed().collect();
            ks.sort_by(|a, b| {
                b.provinces
                    .len()
                    .cmp(&a.provinces.len())
                    .then(a.name.ru.cmp(&b.name.ru))
            });
            for (i, k) in ks.iter().take(10).enumerate() {
                let y = 74.0 + i as f32 * 27.0;
                pen.swatch(52.0, y + 3.0, Vec2::new(14.0, 14.0), k.polit_color);
                pen.text(
                    74.0,
                    y,
                    260.0,
                    format!("{}. {}", i + 1, k.name.ru),
                    "mon_cor_14",
                    Color::BLACK,
                    Align::Left,
                );
                pen.text(
                    330.0,
                    y,
                    70.0,
                    format!("{}", k.provinces.len()),
                    "mon_cor_14",
                    Color::BLACK,
                    Align::Right,
                );
            }
        }
        WinKind::Library => {
            pen.text(
                33.0,
                44.0,
                450.0,
                data.ru("onlinehelpwnd;title"),
                "old_eng_18",
                Color::BLACK,
                Align::Center,
            );
            let mut y = 100.0;
            for line in [
                "F1 — Королевская библиотека (клавиши)",
                "F5 — Правящая династия",
                "F6 — Казна державы",
                "F7 — Преимущества державы",
                "F8 — Обзор провинций",
                "F9 — Ранжировка держав",
                "F10, Num3 — политический обзор (раскраска)",
                "Пробел — своя столица; B — окно города",
                "K — придворные рыцари; Num7 — легенда",
                "G — туман войны (заглушка); M — вся карта",
                "Esc — закрыть окно или открыть меню",
            ] {
                y = pen.text(70.0, y, 380.0, line, "mon_cor_14", INK, Align::Left);
            }
            pen.text(
                70.0,
                y + 8.0,
                380.0,
                "Статьи библиотеки — позже. Щелчок по свитку закрывает его.",
                "arial_10",
                DIM,
                Align::Left,
            );
        }
        WinKind::Court => {
            let title = data.ru_for(
                "top_toolbar;view_knights",
                player.map(|k| k.key.as_str()),
                None,
            );
            pen.text(
                33.0,
                44.0,
                450.0,
                title,
                "old_eng_18",
                Color::BLACK,
                Align::Center,
            );
            let mut y = 92.0;
            if let Some(k) = player {
                y = pen.text(
                    58.0,
                    y,
                    400.0,
                    k.name.ru.clone(),
                    "mon_cor_18",
                    INK,
                    Align::Center,
                ) + 6.0;
            }
            for key in ["marshal", "trader", "cleric", "farmer", "builder", "spy"] {
                let name = w
                    .names
                    .get("knight_professions", key)
                    .map_or(key.to_owned(), |n| n.ru.clone());
                let mut chars = name.chars();
                let cap: String = chars
                    .next()
                    .map(|c| c.to_uppercase().chain(chars).collect())
                    .unwrap_or_default();
                y = pen.text(
                    90.0,
                    y,
                    340.0,
                    format!("{cap} — место свободно"),
                    "mon_cor_14",
                    INK,
                    Align::Left,
                );
            }
            pen.text(
                70.0,
                y + 8.0,
                380.0,
                "Рыцари и их назначение — Q9. Щелчок по свитку закрывает его.",
                "arial_10",
                DIM,
                Align::Left,
            );
        }
        WinKind::Town => {
            let Some(p) = selected else { return };
            pen.text(
                0.0,
                16.0,
                250.0,
                data.ru("buildingsui;wndtxt"),
                "mon_cor_14",
                Color::BLACK,
                Align::Center,
            );
            let town = p.town.clone().unwrap_or_else(|| p.name.ru.clone());
            let mut y = pen.shadowed(
                12.0,
                52.0,
                226.0,
                format!("{} ({})", town, p.name.ru),
                "mon_cor_14",
                LIGHT,
                Align::Center,
            );
            y = pen.shadowed(
                12.0,
                y,
                226.0,
                format!("Замок: уровень {}", p.castle_level),
                "arial_10",
                LIGHT,
                Align::Center,
            ) + 6.0;
            y = pen.shadowed(
                12.0,
                y,
                226.0,
                data.ru("buildingsui;wndavailtxt"),
                "arial_10",
                super::hud::HUD_GOLD,
                Align::Left,
            );
            let avail: Vec<&str> = w
                .buildings_for_castle_level(p.castle_level)
                .map(|b| b.name.as_str())
                .collect();
            let room = ((452.0 - y) / fonts.height("arial_10")).floor().max(1.0) as usize;
            let shown = if avail.len() > room {
                room - 1
            } else {
                avail.len()
            };
            for name in &avail[..shown] {
                y = pen.shadowed(18.0, y, 220.0, *name, "arial_10", LIGHT, Align::Left);
            }
            if shown < avail.len() {
                pen.shadowed(
                    18.0,
                    y,
                    220.0,
                    format!("… и ещё {}", avail.len() - shown),
                    "arial_10",
                    STONE_DIM,
                    Align::Left,
                );
            }
            pen.shadowed(
                12.0,
                470.0,
                226.0,
                "Строительство — Q6",
                "arial_10",
                STONE_DIM,
                Align::Center,
            );
        }
        WinKind::Menu | WinKind::Legend | WinKind::LegendReligion => {}
    }
}
