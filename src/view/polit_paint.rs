//! Художник политической карты: краска провинций поверх нарисованного атласа, чёрные границы и имена —
//! на CPU, как в оригинале (`base.bmp` пересобирается при смене вида), в сырых байтах sRGB.
//!
//! Сила краски — вес подложки из 32 (`keep`): `цвет + (подложка − цвет) × keep / 32`.

use crate::data::bft::BftFont;

pub type Rgb = [u8; 3];

/// Краска одной провинции.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shade {
    /// Сплошной цвет; `None` — подложка.
    pub base: Option<Rgb>,
    /// Цвет диагональных лент (`Images/shtrih.bmp`).
    pub hatch: Option<Rgb>,
    pub keep: u8,
    /// Сколько раз кладётся краска; ленты — начиная с прохода `hatch_from`.
    pub passes: u8,
    pub hatch_from: u8,
}

impl Shade {
    pub fn solid(c: Rgb, keep: u8, passes: u8) -> Self {
        Self {
            base: Some(c),
            keep,
            passes,
            ..Self::default()
        }
    }

    /// Только ленты по подложке.
    pub fn stripes(c: Rgb, keep: u8, passes: u8) -> Self {
        Self {
            hatch: Some(c),
            keep,
            passes,
            ..Self::default()
        }
    }

    pub fn with_hatch(mut self, c: Option<Rgb>, from: u8) -> Self {
        self.hatch = c;
        self.hatch_from = from;
        self
    }

    fn apply(&self, mut px: Rgb, x: u32, y: u32) -> Rgb {
        for pass in 0..self.passes {
            let mut c = self.base.unwrap_or(px);
            if let Some(h) = self.hatch.filter(|_| pass >= self.hatch_from) {
                c = lerp(c, h, hatch_keep(x, y));
            }
            px = lerp(px, c, self.keep);
        }
        px
    }
}

/// `to` с весом `from`, равным `keep` из 32.
pub fn lerp(from: Rgb, to: Rgb, keep: u8) -> Rgb {
    let k = keep as i32;
    std::array::from_fn(|i| {
        let (a, b) = (from[i] as i32, to[i] as i32);
        (b + (a - b) * k / 32).clamp(0, 255) as u8
    })
}

/// Вес цвета под лентой: `(shtrih >> 3) + 1`; лента «/» с периодом 10 px.
fn hatch_keep(x: u32, y: u32) -> u8 {
    match (x + y) % 10 {
        9 => 4,
        8 | 0 => 25,
        _ => 32,
    }
}

/// Пиксель у границы провинций: соседи по стороне и по углу (0 — нет).
struct Edge {
    at: u32,
    own: u8,
    side: [u8; 4],
    corner: [u8; 4],
}

/// Надпись на карте: по центру точки; чёрная либо белая с чёрной тенью.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub font: &'static str,
    pub at: [f32; 2],
    pub bright: bool,
}

pub struct Painter {
    pub w: u32,
    pub h: u32,
    /// Подложка RGBA.
    base: Vec<u8>,
    ids: Vec<u8>,
    edges: Vec<Edge>,
}

impl Painter {
    /// `base` — RGBA, `ids` — провинция каждого пикселя (0 — море).
    pub fn new(w: u32, h: u32, base: Vec<u8>, ids: Vec<u8>) -> Option<Self> {
        let n = (w * h) as usize;
        if base.len() != n * 4 || ids.len() != n {
            return None;
        }
        let id = |x: i32, y: i32| {
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                0
            } else {
                ids[(y as u32 * w + x as u32) as usize]
            }
        };
        let mut edges = Vec::new();
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let own = id(x, y);
                if own == 0 {
                    continue;
                }
                let other = |dx: i32, dy: i32| {
                    let o = id(x + dx, y + dy);
                    if o == own { 0 } else { o }
                };
                let side = [other(1, 0), other(-1, 0), other(0, 1), other(0, -1)];
                let corner = [other(1, 1), other(-1, 1), other(1, -1), other(-1, -1)];
                if side != [0; 4] || corner != [0; 4] {
                    edges.push(Edge {
                        at: y as u32 * w + x as u32,
                        own,
                        side,
                        corner,
                    });
                }
            }
        }
        Some(Self {
            w,
            h,
            base,
            ids,
            edges,
        })
    }

    /// Краски (по номеру провинции) и границы, без имён.
    pub fn paint(&self, shades: &[Shade], border: impl Fn(u8, u8) -> bool) -> Vec<u8> {
        let mut out = self.base.clone();
        for (i, (px, &id)) in out.as_chunks_mut::<4>().0.iter_mut().zip(&self.ids).enumerate() {
            let Some(s) = shades.get(id as usize).filter(|s| id != 0 && s.passes > 0) else {
                continue;
            };
            let i = i as u32;
            let c = s.apply([px[0], px[1], px[2]], i % self.w, i / self.w);
            px[..3].copy_from_slice(&c);
        }
        for e in &self.edges {
            let hit = |v: &[u8; 4]| v.iter().any(|&o| o != 0 && border(e.own, o));
            let keep = if hit(&e.side) {
                13
            } else if hit(&e.corner) {
                25
            } else {
                continue;
            };
            let o = e.at as usize * 4;
            let c = lerp([out[o], out[o + 1], out[o + 2]], [0; 3], keep);
            out[o..o + 3].copy_from_slice(&c);
        }
        out
    }

    /// Имя; у правого края карты оно сдвигается внутрь.
    pub fn label(&self, out: &mut [u8], font: &BftFont, l: &Label) {
        let w = font.measure(&l.text);
        let edge = self.w as f32;
        let cx = if l.at[0] + w / 2.0 > edge {
            edge - w / 2.0 - 3.0
        } else {
            l.at[0]
        };
        let x = (cx - w / 2.0).round() as i32;
        let y = (l.at[1] - font.height as f32 / 2.0).round() as i32;
        if l.bright {
            self.text(out, font, &l.text, x + 1, y + 1, [0; 3]);
            self.text(out, font, &l.text, x, y, [255; 3]);
        } else {
            self.text(out, font, &l.text, x, y, [0; 3]);
        }
    }

    fn text(&self, out: &mut [u8], font: &BftFont, s: &str, x: i32, y: i32, c: Rgb) {
        for (ch, gx) in font.layout(s) {
            let Some(g) = font.glyph(ch) else { continue };
            for row in 0..font.height {
                let py = y + row as i32;
                if py < 0 || py >= self.h as i32 {
                    continue;
                }
                for col in 0..g.width {
                    let px = x + gx as i32 + col as i32;
                    if px < 0 || px >= self.w as i32 {
                        continue;
                    }
                    let Some(&a) = font.coverage.get(g.offset + (row * g.width + col) as usize)
                    else {
                        return;
                    };
                    let o = (py as u32 * self.w + px as u32) as usize * 4;
                    for i in 0..3 {
                        let (from, to) = (out[o + i] as i32, c[i] as i32);
                        out[o + i] = (from + (to - from) * a.min(252) as i32 / 252) as u8;
                    }
                }
            }
        }
    }
}

/// Шрифт имени державы по числу её провинций.
pub fn kingdom_font(provinces: usize) -> &'static str {
    match provinces {
        0 | 1 => "mon_cor_12",
        2 | 3 => "mon_cor_14",
        4 | 5 => "mon_cor_16",
        6 | 7 => "mon_cor_18",
        _ => "mon_cor_20",
    }
}

/// Провинция, над которой стоит имя державы: с наибольшим числом своих соседей; при равенстве — та,
/// чья точка ближе к середине державы.
pub fn kingdom_seat(
    own: &[u8],
    adjacency: &[Vec<u8>],
    pos: impl Fn(u8) -> Option<[f32; 2]>,
) -> Option<u8> {
    let links = |p: u8| {
        adjacency
            .get(p as usize)
            .map_or(0, |a| a.iter().filter(|o| own.contains(o)).count())
    };
    let best = own.iter().map(|&p| links(p)).max()?;
    let first = own.iter().copied().find(|&p| links(p) == best);
    if best <= 1 {
        return first;
    }
    let pts: Vec<[f32; 2]> = own.iter().filter_map(|&p| pos(p)).collect();
    let n = pts.len().max(1) as f32;
    let (cx, cy) = (
        pts.iter().map(|p| p[0]).sum::<f32>() / n,
        pts.iter().map(|p| p[1]).sum::<f32>() / n,
    );
    own.iter()
        .copied()
        .filter(|&p| links(p) == best)
        .filter_map(|p| pos(p).map(|v| (p, (v[0] - cx).powi(2) + (v[1] - cy).powi(2))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(p, _)| p)
        .or(first)
}

/// `namepos.in2`: точка имени каждой провинции (индекс — номер).
pub fn parse_name_positions(text: &str) -> Vec<Option<[f32; 2]>> {
    let mut out = vec![None; 256];
    for l in text.lines() {
        let Some((id, v)) = l.split_once('=') else {
            continue;
        };
        let (Ok(id), Some((x, y))) = (id.trim().parse::<usize>(), v.split_once(',')) else {
            continue;
        };
        if let (Ok(x), Ok(y), Some(slot)) =
            (x.trim().parse(), y.trim().parse(), out.get_mut(id))
        {
            *slot = Some([x, y]);
        }
    }
    out
}

/// Шкала отношений и риска мятежа: от зелёного к красному.
pub const BAR: [Rgb; 11] = [
    [101, 186, 0],
    [125, 206, 0],
    [152, 207, 0],
    [184, 208, 0],
    [213, 209, 0],
    [230, 208, 0],
    [227, 187, 0],
    [220, 144, 0],
    [211, 93, 0],
    [203, 46, 0],
    [185, 10, 0],
];

/// Отношения −1000…1000: чем дальше от нуля, тем гуще краска.
pub fn relation_shade(v: i32) -> Shade {
    let lvl = ((v.clamp(-1000, 1000) + 1000) * 9 / 2000).min(8);
    let c = BAR[if lvl >= 4 { 8 - lvl } else { 10 - lvl } as usize];
    Shade::solid(c, (32 - (lvl - 4).abs() * 5) as u8, 1)
}

/// Риск мятежа в процентах со знаком.
pub fn risk_shade(risk: i64) -> Shade {
    Shade::solid(BAR[((risk.clamp(-20, 20) + 20) * 11 / 41) as usize], 19, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painter() -> Painter {
        // 4×2: море, провинции 1, 1, 2
        let ids = vec![0, 1, 1, 2, 0, 1, 1, 2];
        Painter::new(4, 2, vec![200; 32], ids).unwrap()
    }

    #[test]
    fn shades_land_only_and_borders_between_provinces() {
        let p = painter();
        let shades = [
            Shade::solid([0; 3], 0, 1), // море не красится
            Shade::solid([100, 0, 0], 16, 1),
            Shade::default(),
        ];
        let out = p.paint(&shades, |_, _| false);
        assert_eq!(out[0..3], [200, 200, 200]);
        assert_eq!(out[4..7], [150, 100, 100]);
        assert_eq!(out[12..15], [200, 200, 200]);
        let out = p.paint(&shades, |a, b| a != b);
        assert_eq!(out[4..7], [150, 100, 100], "берег — не граница");
        assert_eq!(out[8], (150 * 13 / 32) as u8);
        assert_eq!(out[12], (200 * 13 / 32) as u8);
    }

    #[test]
    fn hatch_covers_the_diagonal() {
        let s = Shade::stripes([0, 0, 0], 0, 1);
        assert_eq!(s.apply([255; 3], 4, 5), [31; 3]);
        assert_eq!(s.apply([255; 3], 4, 4)[0], 199);
        assert_eq!(s.apply([255; 3], 2, 2), [255; 3]);
    }

    #[test]
    fn scales_at_the_ends() {
        assert_eq!(relation_shade(1000).base, Some(BAR[0]));
        assert_eq!(relation_shade(1000).keep, 12);
        assert_eq!(relation_shade(0).keep, 32, "ровные отношения не красятся");
        assert_eq!(relation_shade(-1000).base, Some(BAR[10]));
        assert_eq!(risk_shade(-50).base, Some(BAR[0]));
        assert_eq!(risk_shade(90).base, Some(BAR[10]));
    }

    #[test]
    fn seat_is_the_most_connected_province() {
        let adj = vec![vec![], vec![2], vec![1, 3], vec![2, 4], vec![3]];
        let pos = |p: u8| Some([p as f32 * 10.0, 0.0]);
        assert_eq!(kingdom_seat(&[1, 2, 3], &adj, pos), Some(2));
        assert_eq!(kingdom_seat(&[4], &adj, pos), Some(4));
        assert_eq!(kingdom_seat(&[], &adj, pos), None);
    }

    #[test]
    fn shipped_name_positions() {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/web/assets/maps/namepos.in2");
        let v = parse_name_positions(&String::from_utf8_lossy(&std::fs::read(p).unwrap()));
        assert_eq!(v[1], Some([214.0, 1119.0]));
        assert_eq!(v.iter().flatten().count(), 168);
    }
}
