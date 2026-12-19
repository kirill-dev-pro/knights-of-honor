//! Таблица-подстановка (LUT) для шейдера политкарты: 256×4 RGBA, столбец = id провинции.
//!
//! Карта id (`realms.bmp`) загружается в GPU один раз; при смене владельцев, наведения или
//! выбора переписывается только эта таблица (4 КБ), а не текстура 1400×1400.
//!
//! | строка | RGB | A |
//! |---|---|---|
//! | 0 | цвет владельца (`polit_color`, sRGB) | 255 — у провинции есть владелец |
//! | 1 | цвет сюзерена владельца (штриховка вассала) | 255 — владелец вассал |
//! | 2 | R: провинция под курсором, G: выбранная, B: в тумане | 255 — государство под курсором |
//! | 3 | R: земли игрока, G: номер владельца + 1 (границы государств) | 255 — государство выбранной провинции |

use crate::data::politmap::ProvinceId;
use crate::data::world::PeriodSetup;

pub const LUT_W: usize = 256;
pub const LUT_ROWS: usize = 4;

/// Что подсвечивать поверх раскраски по владельцам.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Highlight {
    pub hovered: Option<ProvinceId>,
    pub selected: Option<ProvinceId>,
    /// Индекс государства игрока в [`PeriodSetup::kingdoms`].
    pub player: Option<usize>,
}

fn px(lut: &mut [u8], row: usize, id: usize) -> &mut [u8] {
    let i = (row * LUT_W + id) * 4;
    &mut lut[i..i + 4]
}

/// Собирает LUT. `visible[id] == false` — провинция под туманом (если `visible` задан).
pub fn build(setup: &PeriodSetup, hl: Highlight, visible: Option<&[bool]>) -> Vec<u8> {
    let mut lut = vec![0u8; LUT_W * LUT_ROWS * 4];
    let hovered_owner = hl.hovered.and_then(|p| setup.owner_index(p));
    let selected_owner = hl.selected.and_then(|p| setup.owner_index(p));
    for (id, owner) in setup.owner.iter().enumerate().take(LUT_W) {
        let Some(ki) = *owner else { continue };
        let k = &setup.kingdoms[ki];
        let [r, g, b] = k.polit_color;
        px(&mut lut, 0, id).copy_from_slice(&[r, g, b, 255]);
        if let Some(s) = k.suzerain {
            let [r, g, b] = setup.kingdoms[s].polit_color;
            px(&mut lut, 1, id).copy_from_slice(&[r, g, b, 255]);
        }
        let flag = |on: bool| if on { 255 } else { 0 };
        let fogged = visible.is_some_and(|v| !v.get(id).copied().unwrap_or(false));
        px(&mut lut, 2, id).copy_from_slice(&[
            flag(hl.hovered == Some(id as ProvinceId)),
            flag(hl.selected == Some(id as ProvinceId)),
            flag(fogged),
            flag(hovered_owner == Some(ki)),
        ]);
        px(&mut lut, 3, id).copy_from_slice(&[
            flag(hl.player == Some(ki)),
            (ki + 1).min(255) as u8,
            0,
            flag(selected_owner == Some(ki)),
        ]);
    }
    lut
}

/// Видимость для заглушки тумана войны: земли государства игрока, его вассалов и сюзерена
/// плюс сухопутные соседи всего этого. `adjacency` — из [`crate::data::politmap::PoliticalMap::adjacency`].
pub fn fog_visibility(
    setup: &PeriodSetup,
    player: usize,
    adjacency: &[Vec<ProvinceId>],
) -> Vec<bool> {
    let mut vis = vec![false; LUT_W];
    let ours = |ki: usize| {
        ki == player
            || setup.kingdoms[ki].suzerain == Some(player)
            || setup.kingdoms[player].suzerain == Some(ki)
    };
    for (id, owner) in setup.owner.iter().enumerate().take(LUT_W) {
        if owner.is_some_and(ours) {
            vis[id] = true;
            for &n in adjacency.get(id).map(Vec::as_slice).unwrap_or(&[]) {
                vis[n as usize] = true;
            }
        }
    }
    vis
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::world::{Kingdom, LocalName, Period, PeriodSetup};

    fn kingdom(key: &str, color: [u8; 3], provinces: Vec<ProvinceId>) -> Kingdom {
        Kingdom {
            id: 0,
            key: key.into(),
            name: LocalName::new(key, key),
            capital: provinces.first().copied(),
            religion: "catholic".into(),
            fame: 0,
            human: false,
            provinces,
            suzerain: None,
            polit_color: color,
            polit_color_index: 0,
            color1: 0,
            color2: 0,
            ornament: 0,
            shield: 0,
            family: None,
        }
    }

    fn setup() -> PeriodSetup {
        // 0: A владеет 1, 2; 1: B (вассал A) владеет 3; 2: C владеет 5; провинция 4 ничья
        let mut b = kingdom("B", [0, 0, 200], vec![3]);
        b.suzerain = Some(0);
        let kingdoms = vec![
            kingdom("A", [200, 0, 0], vec![1, 2]),
            b,
            kingdom("C", [0, 200, 0], vec![5]),
        ];
        let mut owner = vec![None; 169];
        for (ki, k) in kingdoms.iter().enumerate() {
            for &p in &k.provinces {
                owner[p as usize] = Some(ki);
            }
        }
        PeriodSetup {
            period: Period::High,
            label: LocalName::default(),
            kingdoms,
            owner,
        }
    }

    fn at(lut: &[u8], row: usize, id: usize) -> [u8; 4] {
        lut[(row * LUT_W + id) * 4..][..4].try_into().unwrap()
    }

    #[test]
    fn owner_and_vassal_rows() {
        let lut = build(&setup(), Highlight::default(), None);
        assert_eq!(lut.len(), 256 * 4 * 4);
        assert_eq!(at(&lut, 0, 1), [200, 0, 0, 255]);
        assert_eq!(at(&lut, 0, 3), [0, 0, 200, 255]);
        assert_eq!(at(&lut, 0, 4), [0, 0, 0, 0]); // ничья
        assert_eq!(at(&lut, 0, 0), [0, 0, 0, 0]); // море
        assert_eq!(at(&lut, 1, 3), [200, 0, 0, 255]); // штриховка цветом сюзерена
        assert_eq!(at(&lut, 1, 1)[3], 0);
    }

    #[test]
    fn highlight_flags() {
        let hl = Highlight {
            hovered: Some(2),
            selected: Some(5),
            player: Some(1),
        };
        let lut = build(&setup(), hl, None);
        assert_eq!(at(&lut, 2, 2), [255, 0, 0, 255]); // под курсором, его государство
        assert_eq!(at(&lut, 2, 1), [0, 0, 0, 255]); // то же государство
        assert_eq!(at(&lut, 2, 5), [0, 255, 0, 0]); // выбранная
        assert_eq!(at(&lut, 3, 5), [0, 3, 0, 255]); // государство выбранной, владелец №2
        assert_eq!(at(&lut, 3, 3), [255, 2, 0, 0]); // игрок, владелец №1
    }

    #[test]
    fn fog_reveals_own_vassal_lands_and_neighbours() {
        let s = setup();
        let mut adj = vec![Vec::new(); 256];
        adj[3] = vec![4];
        adj[4] = vec![3, 5];
        adj[5] = vec![4];
        // игрок — B (вассал A): видит своё, земли сюзерена и соседа 4, но не 5
        let vis = fog_visibility(&s, 1, &adj);
        assert!(vis[1] && vis[2] && vis[3] && vis[4]);
        assert!(!vis[5]);
        let lut = build(&s, Highlight::default(), Some(&vis));
        assert_eq!(at(&lut, 2, 5)[2], 255);
        assert_eq!(at(&lut, 2, 1)[2], 0);
    }
}
