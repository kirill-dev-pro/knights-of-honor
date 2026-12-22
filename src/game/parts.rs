//! Общие детали панелей оригинала на холсте [`Canvas`]: гербы, портреты в рамке должности, ячейки
//! отрядов, навыки, постройки — и теги строк (`<KINGDOM:gen>`, `<REALM:prep>`, `<KINGHOOD>`…).

use bevy::prelude::*;

use super::court::{frame_cell, frame_kind, portrait_src};
use super::load::GameData;
use super::orig::{Canvas, OrigTexts, Tip, rgb, upper_first};
use crate::data::politmap::ProvinceId;
use crate::data::screens::IRect;
use crate::data::world::Period;
use crate::sim::army::Squad;
use crate::sim::court::{Knight, RoyalRole};
use crate::sim::family::FamilyTables;
use crate::sim::knights::{KnightTables, Skill, skill_tooltip};
use crate::sim::tables::{BuildingId, Faith};
use crate::sim::{SimTables, SimWorld};

/// Сторона малой ячейки отряда (`small_size`).
pub const SQUAD: i32 = 31;

/// Имя файла по id из данных (`man at arms` → `man_at_arms`).
pub fn slug(id: &str) -> String {
    id.to_lowercase().replace(' ', "_")
}

/// Медальон веры `Castle interface/Religion` (два кадра 46 × 46).
pub fn faith_medal(f: Faith) -> &'static str {
    match f {
        Faith::Catholic => "castle_r/catholic/catholic",
        Faith::Orthodox => "castle_r/ortodox/orthodox",
        Faith::Muslim => "castle_r/muslim/muslim",
        Faith::Pagan => "castle_r/pagan/pagan",
    }
}

/// Цвет полоски численности (`clr_max|mid|min` раскладок армии).
pub fn health_color(men: u32, size: u32) -> Color {
    if men * 3 >= size * 2 {
        rgb(0, 255, 0)
    } else if men * 3 >= size {
        rgb(255, 180, 0)
    } else {
        rgb(255, 0, 0)
    }
}

impl<A> Canvas<'_, A> {
    /// Герб державы: 67 × 83 (`big`) или 27 × 33.
    pub fn shield(&mut self, data: &GameData, period: Period, k: usize, big: bool, x: i32, y: i32) {
        let atlas = data.world.shield_atlas;
        let (name, g) = if big {
            ("ui/shields_big", atlas.big)
        } else {
            ("ui/shields_small", atlas.small)
        };
        let Some(i) = data.world.period(period).kingdoms.get(k).map(|x| x.shield as u32) else {
            return;
        };
        let (cw, ch) = (g.cell[0] as i32, g.cell[1] as i32);
        self.part(
            name,
            IRect::new((i % g.cols) as i32 * cw, (i / g.cols) as i32 * ch, cw, ch),
            x,
            y,
        );
    }

    /// Портрет рыцаря 59 × 66 в рамке должности, с короной короля или принца.
    pub fn knight(&mut self, kt: &KnightTables, kn: &Knight, x: i32, y: i32) {
        let [sx, sy, w, h] = portrait_src(kn.portrait, false);
        self.part(
            "ui/court/portraits_normal",
            IRect::new(sx, sy, w, h),
            x + 5,
            y + 2,
        );
        let c = frame_cell(kt, kn);
        self.part(
            &format!("marshals/{}", frame_kind(kn)),
            IRect::new((c % 3) * 59, (c / 3) * 66, 59, 66),
            x,
            y,
        );
        match kn.royal_role {
            Some(RoyalRole::King) => self.image("crown/king_crown", x - 3, y - 1),
            Some(_) => self.image("crown/prince_crown", x - 3, y - 1),
            None => {}
        }
    }

    /// Отряд 31 × 31 с зелёной полоской численности; `sel` — светлая рамка выбора.
    pub fn squad(&mut self, t: &SimTables, s: &Squad, x: i32, y: i32, sel: bool) {
        let d = t.army.def(s.unit);
        self.image(&format!("unit_s/{}", slug(&d.id)), x, y);
        let size = d.size.max(1);
        let full = (s.men * SQUAD as u32 / size).min(SQUAD as u32) as i32;
        self.fill(IRect::new(x, y + SQUAD - 2, full, 2), health_color(s.men, size));
        if sel {
            self.image("castle/buy_army/armyslot", x, y);
        }
    }

    /// Навык маршала 39 × 33 (картинка 35 × 29 в рамке); уровень 0 — пустое место.
    pub fn skill(&mut self, skill: Option<(Skill, u8)>, x: i32, y: i32, on: bool) {
        match skill {
            Some((s, l)) => self.part(
                &format!("skill/{}", s.id()),
                IRect::new(0, (l.clamp(1, 3) as i32 - 1) * 29, 35, 29),
                x + 2,
                y + 2,
            ),
            None => self.image("skill/no_skill", x + 2, y + 2),
        }
        let f = i32::from(on);
        self.part("skill/border", IRect::new(0, f * 33, 39, 33), x, y);
    }

    /// Значок постройки 66 × 41.
    pub fn building(&mut self, b: BuildingId, frame: i32, x: i32, y: i32) {
        let (col, row) = ((b % 17) as i32, (b / 17) as i32);
        self.part(
            "ui/town/buildings",
            IRect::new(col * 66, row * 205 + frame * 41, 66, 41),
            x,
            y,
        );
    }

    /// Ряд значков шкалы (`CGranaryMeter`, `CPeopleMeter`) с шагом `step`; не влезли — теснее.
    pub fn meter(&mut self, name: &str, step: i32, n: i32, x: i32, y: i32, w: i32) {
        let step = (step as f32).min(w as f32 / n.max(1) as f32);
        for i in 0..n {
            self.image(name, x + (i as f32 * step) as i32, y);
        }
    }
}

/// О ком и о чём строка: держава и провинция.
#[derive(Clone, Copy)]
pub struct Names<'a> {
    pub data: &'a GameData,
    pub ft: Option<&'a FamilyTables>,
    pub w: &'a SimWorld,
}

impl Names<'_> {
    pub fn kingdom(&self, k: usize, case: &str) -> String {
        let key = &self.w.kingdoms[k].key;
        self.data
            .declension
            .form(key, case)
            .map(str::to_owned)
            .or_else(|| {
                let setup = self.data.world.period(self.w.period);
                setup.kingdoms.get(k).map(|x| x.name.ru.clone())
            })
            .unwrap_or_else(|| key.clone())
    }

    /// «Королевство», «княжество» — по титулу державы.
    pub fn kinghood(&self, k: usize, case: &str) -> String {
        self.ft.map_or_else(String::new, |ft| {
            let t = ft.kingdom_titles(self.w.period, &self.w.kingdoms[k].key);
            ft.kinghood(&t.title, case)
        })
    }

    /// «Король», «князь», «хан» — титул правителя.
    pub fn king_title(&self, k: usize, case: &str) -> String {
        self.ft.map_or_else(String::new, |ft| {
            let t = ft.kingdom_titles(self.w.period, &self.w.kingdoms[k].key);
            ft.title(&t.king, case)
        })
    }

    pub fn realm(&self, p: ProvinceId, case: &str) -> String {
        let info = self.data.world.province(p);
        info.and_then(|x| self.data.declension.form(&x.key, case))
            .map(str::to_owned)
            .or_else(|| info.map(|x| x.name.ru.clone()))
            .unwrap_or_default()
    }

    /// Тег державы `k` и провинции `p`.
    pub fn tag(&self, k: Option<usize>, p: Option<ProvinceId>, name: &str, case: &str) -> Option<String> {
        match name {
            "KINGDOM" => k.map(|k| self.kingdom(k, case)),
            "KINGHOOD" => k.map(|k| self.kinghood(k, case)),
            "REALM" | "PROVINCE" => p.map(|p| self.realm(p, case)),
            _ => None,
        }
    }

    pub fn tip(&self, texts: &OrigTexts, key: &str, k: Option<usize>, p: Option<ProvinceId>) -> Tip {
        texts.tip(key).fill(|n, c| self.tag(k, p, n, c))
    }
}

/// Подсказка рыцаря: строка `key` с его именем, титулом и должностью.
pub fn knight_tip(
    texts: &OrigTexts,
    kt: &KnightTables,
    kn: &Knight,
    key: &str,
    extra: impl Fn(&str, &str) -> Option<String>,
) -> Tip {
    let mut t = texts.tip(key).fill(|n, c| {
        let (case, cap) = if c == "cap" { ("base", true) } else { (c, false) };
        let n = if n == "NAME" { "NOBLE" } else { n };
        let s = kt.knight_tag(kn, n, case).or_else(|| extra(n, case))?;
        Some(if cap { upper_first(&s) } else { s })
    });
    t.title = upper_first(&t.title);
    t
}

/// Подсказка навыка: имя и уровни.
pub fn skill_tip(kt: &KnightTables, s: Skill, level: u8) -> Tip {
    Tip::new(kt.skill(s).name.clone(), skill_tooltip(kt, s, level))
}

/// Подсказка отряда: имя и описание `ui_help;<отряд>_d`.
pub fn squad_tip(texts: &OrigTexts, t: &SimTables, s: &Squad) -> Tip {
    let d = t.army.def(s.unit);
    let mut tip = texts.tip(&d.id.to_lowercase()).fill(|_, _| None);
    tip.title = format!("{} ({}/{})", d.name, s.men, d.size);
    tip
}
