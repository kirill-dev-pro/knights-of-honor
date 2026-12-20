//! Наполнение окон данными партии. Геометрия — из раскладок `.in2` (прямоугольники контролов),
//! где контролов нет (окно собрано на чужом фоне) — свои отступы по фону.
//! Всё, что ещё не реализовано, помечено номером задачи очереди (Q5, Q6, Q9, Q23).

use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::load::{GameData, Session};
use super::text::{Align, BitmapText, Fonts};
use super::ui::WinKind;
use crate::data::politmap::ProvinceId;
use crate::data::world::{AtlasGrid, Kingdom, PeriodSetup, ProvinceInfo};
use crate::sim::SimWorld;
use crate::sim::tables::Faith;

const INK: Color = Color::srgb(59.0 / 255.0, 54.0 / 255.0, 24.0 / 255.0);
const DIM: Color = Color::srgb(0.35, 0.31, 0.22);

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

/// Владелец провинции для окна «Провинция».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerView {
    /// Индекс в [`PeriodSetup::kingdoms`] (тот же, что в `SimWorld::kingdoms`).
    pub kingdom: usize,
    pub suzerain: Option<usize>,
    pub capital: bool,
    /// Ключ веры государства (`relig;<key>`).
    pub faith: &'static str,
    /// Вера жителей провинции, если известна (живая — из мира).
    pub province_faith: Option<&'static str>,
}

/// Живой владелец провинции `id`: из мира кампании (взятие замка Q17, мятеж, наследство, задания),
/// пока мира нет — из данных эпохи. Сюзерен, столица и вера — тоже живые.
pub fn province_owner(
    setup: &PeriodSetup,
    world: Option<&SimWorld>,
    id: ProvinceId,
) -> Option<OwnerView> {
    match world {
        Some(w) => {
            let p = w.province(id)?;
            let k = p.owner?;
            let ks = w.kingdoms.get(k)?;
            Some(OwnerView {
                kingdom: k,
                suzerain: ks.suzerain,
                capital: ks.capital == Some(id),
                faith: ks.religion.faith().id(),
                province_faith: Some(p.faith.id()),
            })
        }
        None => {
            let k = setup.owner_index(id)?;
            let ks = &setup.kingdoms[k];
            Some(OwnerView {
                kingdom: k,
                suzerain: ks.suzerain,
                capital: ks.capital == Some(id),
                faith: Faith::parse(&ks.religion).map_or("catholic", |f| f.id()),
                province_faith: None,
            })
        }
    }
}

/// Пересобирает содержимое окна `kind` в контейнере `parent`.
#[allow(clippy::too_many_arguments)]
pub fn fill(
    commands: &mut Commands,
    parent: Entity,
    kind: WinKind,
    data: &GameData,
    session: &Session,
    world: Option<&SimWorld>,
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
        // свиток «I'll Lead» рисует `battle_view.rs`
        WinKind::Lead => {}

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
            // живой владелец (после взятия замка — новый), а не стартовый эпохи
            let owner = province_owner(setup, world, p.id);
            let mut y = 96.0;
            let x = 104.0;
            if let Some(o) = owner
                && let Some(k) = setup.kingdoms.get(o.kingdom)
            {
                // для смоука (web/smoke_q17.cjs): владелец в окне после взятия
                info!("окно провинции: {} — владелец {}", p.name.ru, k.name.ru);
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
                if let Some(s) = o.suzerain.and_then(|s| setup.kingdoms.get(s)) {
                    y = pen.text(
                        x,
                        y,
                        460.0,
                        format!("Вассал государства {}", s.name.ru),
                        "mon_cor_14",
                        INK,
                        Align::Left,
                    );
                }
                if o.capital {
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
                    data.ru(&format!("relig;{}", o.faith))
                );
                let pf = o.province_faith.or(p
                    .religion
                    .as_deref()
                    .and_then(|r| Faith::parse(r).map(|f| f.id())));
                if let Some(r) = pf.filter(|r| *r != o.faith) {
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
        // король, королева, дети, таланты, наследник, претензии — `family::FamilyPlugin` (Q10)
        WinKind::Dynasty => {}
        // картины, товары, подсказки и малая победа — `advantages::AdvantagesPlugin` (Q8)
        WinKind::Advantages => {}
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
        // окно города рисует `super::town` (Q6)
        WinKind::Town => {}
        // армию и найм рисует `super::army_ui` (Q14)
        WinKind::Army | WinKind::Recruit | WinKind::Battle | WinKind::BattleResult => {}
        WinKind::Menu | WinKind::Legend | WinKind::LegendReligion => {}
        WinKind::Diplomacy | WinKind::Rumors | WinKind::Election | WinKind::Religion => {}
    }
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use super::*;
    use crate::data::world::{Period, WorldData, WorldSources};
    use crate::sim::{SimConfig, SimSources, SimTables};

    fn read(rel: &str) -> Vec<u8> {
        std::fs::read(format!(
            "{}/web/assets/data/{rel}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    fn tables() -> &'static SimTables {
        static T: OnceLock<SimTables> = OnceLock::new();
        T.get_or_init(|| {
            let b: Vec<Vec<u8>> = SimSources::FILES.iter().map(|f| read(f)).collect();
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
            let f = |n: &str| read(&format!("{n}.json"));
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

    /// Окно провинции после взятия: владелец — живой из мира, а не стартовый эпохи.
    #[test]
    fn province_window_owner_is_live_after_capture() {
        let (wd, t) = (world_data(), tables());
        let setup = wd.period(Period::High);
        let mut w = SimWorld::new(wd, t, Period::High, 0, SimConfig::default());
        let de = setup.kingdom_index("Germany").expect("Германия");
        let en = setup.kingdom_index("England").expect("Англия");
        let id = setup.kingdoms[de].capital.expect("столица Германии");
        // до мира и до взятия — владелец эпохи
        let before = province_owner(setup, None, id).expect("владелец");
        assert_eq!(before.kingdom, de);
        assert!(before.capital);
        let live = province_owner(setup, Some(&w), id).expect("живой владелец");
        assert_eq!((live.kingdom, live.capital), (de, true));
        w.conquer(t, id, en).expect("взятие");
        let after = province_owner(setup, Some(&w), id).expect("владелец после взятия");
        assert_eq!(after.kingdom, en, "живой владелец — Англия");
        assert!(
            !after.capital,
            "чужая столица не становится столицей захватчика"
        );
        assert_eq!(after.faith, "catholic");
        // данные эпохи не тронуты
        assert_eq!(setup.owner_index(id), Some(de));
    }
}
