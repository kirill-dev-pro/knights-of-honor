//! Растровые шрифты `.bft` (сигнатура `tnof`) — порт `tools/koh_bft.py`, формат в `art/README.md`.
//!
//! | смещение | размер | поле |
//! |---|---|---|
//! | 0x00 | 4 | `tnof` |
//! | 0x04 | u32 | версия (2) |
//! | 0x08 | u32 | флаги: 1 сглаживание, 2 жирный, 4 курсив |
//! | 0x0C | u16 | высота строки, px |
//! | 0x0E | u16 | число диапазонов символов |
//! | 0x10 | 48×u16 | имя гарнитуры UTF-16LE до NUL |
//! | 0x74 | u16×4 | кегль, ascent, 0, descent |
//! | 0x82 | 8×N | диапазоны: u16 первый, u16 конец (не включ.), u32 смещение первого глифа |
//! | глиф | 12 + B×H | f32 A, f32 B, f32 C (ABC-ширины Windows; B — ширина битмапа, шаг = A+B+C), затем B×H байт покрытия |
//!
//! Покрытие 0..252 (у сглаженных шаг 28). В RU 1.05 у всех 57 шрифтов есть кириллица (U+0410…U+044F).
//! Атлас глифов собирается здесь же (белый RGBA с альфой = покрытие) — его рисует `game::font`.

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BftError {
    NotBft,
    Truncated(&'static str),
}

impl fmt::Display for BftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotBft => write!(f, "нет сигнатуры tnof"),
            Self::Truncated(what) => write!(f, ".bft обрезан: {what}"),
        }
    }
}

impl std::error::Error for BftError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    /// Отступ слева до битмапа (может быть отрицательным).
    pub a: f32,
    /// Ширина битмапа, px.
    pub width: u32,
    /// Отступ справа после битмапа.
    pub c: f32,
    /// Смещение покрытия глифа в [`BftFont::coverage`].
    pub offset: usize,
}

impl Glyph {
    pub fn advance(&self) -> f32 {
        self.a + self.width as f32 + self.c
    }
}

#[derive(Debug, Clone)]
pub struct BftFont {
    pub face: String,
    pub flags: u32,
    pub height: u32,
    pub point_size: u16,
    pub ascent: u16,
    pub descent: u16,
    pub glyphs: BTreeMap<char, Glyph>,
    /// Покрытие всех глифов подряд: `width × height` байт на глиф, строки сверху вниз.
    pub coverage: Vec<u8>,
}

fn rd_u16(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}
fn rd_u32(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
fn rd_f32(b: &[u8], o: usize) -> Option<f32> {
    Some(f32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

impl BftFont {
    pub fn parse(data: &[u8]) -> Result<Self, BftError> {
        if data.get(..4) != Some(b"tnof") {
            return Err(BftError::NotBft);
        }
        let hdr = BftError::Truncated("заголовок");
        let flags = rd_u32(data, 8).ok_or(hdr.clone())?;
        let height = rd_u16(data, 0x0c).ok_or(hdr.clone())? as u32;
        let nranges = rd_u16(data, 0x0e).ok_or(hdr.clone())? as usize;
        let mut face = Vec::new();
        for i in 0..48 {
            match rd_u16(data, 0x10 + i * 2) {
                Some(0) | None => break,
                Some(c) => face.push(c),
            }
        }
        let point_size = rd_u16(data, 0x74).ok_or(hdr.clone())?;
        let ascent = rd_u16(data, 0x76).ok_or(hdr.clone())?;
        let descent = rd_u16(data, 0x7a).ok_or(hdr)?;
        let mut glyphs = BTreeMap::new();
        let mut coverage = Vec::new();
        for r in 0..nranges {
            let base = 0x82 + r * 8;
            let (first, end, off) = (
                rd_u16(data, base).ok_or(BftError::Truncated("диапазоны"))?,
                rd_u16(data, base + 2).ok_or(BftError::Truncated("диапазоны"))?,
                rd_u32(data, base + 4).ok_or(BftError::Truncated("диапазоны"))? as usize,
            );
            let mut p = off;
            for code in first..end {
                let g = BftError::Truncated("глиф");
                let a = rd_f32(data, p).ok_or(g.clone())?;
                let b = rd_f32(data, p + 4).ok_or(g.clone())?;
                let c = rd_f32(data, p + 8).ok_or(g.clone())?;
                p += 12;
                let width = b.round().max(0.0) as u32;
                let n = (width * height) as usize;
                let bits = data.get(p..p + n).ok_or(g)?;
                p += n;
                if let Some(ch) = char::from_u32(code as u32) {
                    glyphs.insert(
                        ch,
                        Glyph {
                            a,
                            width,
                            c,
                            offset: coverage.len(),
                        },
                    );
                    coverage.extend_from_slice(bits);
                }
            }
        }
        Ok(Self {
            face: String::from_utf16_lossy(&face),
            flags,
            height,
            point_size,
            ascent,
            descent,
            glyphs,
            coverage,
        })
    }

    /// Символ, которым шрифт нарисует `ch`: сам `ch`; для «ё» — «е» (в части шрифтов RU 1.05 её нет,
    /// игра пишет «е»); типографские кавычки и тире — ASCII; иначе `?`.
    pub fn resolve(&self, ch: char) -> Option<char> {
        let alt = match ch {
            'ё' => 'е',
            'Ё' => 'Е',
            '«' | '»' | '„' | '“' | '”' => '"',
            '—' | '–' => '-',
            '\u{a0}' => ' ',
            _ => '?',
        };
        [ch, alt, '?']
            .into_iter()
            .find(|c| self.glyphs.contains_key(c))
    }

    /// Глиф символа (с заменами из [`Self::resolve`]).
    pub fn glyph(&self, ch: char) -> Option<&Glyph> {
        self.resolve(ch).and_then(|c| self.glyphs.get(&c))
    }

    /// Ширина строки в пикселях (сумма шагов A+B+C).
    pub fn measure(&self, text: &str) -> f32 {
        text.chars()
            .filter_map(|c| self.glyph(c))
            .map(Glyph::advance)
            .sum()
    }

    /// Раскладка строки: (символ, x левого края битмапа) для глифов с ненулевой шириной.
    pub fn layout(&self, text: &str) -> Vec<(char, f32)> {
        let mut x = 0.0f32;
        let mut out = Vec::new();
        for ch in text.chars() {
            let Some(key) = self.resolve(ch) else {
                continue;
            };
            let g = &self.glyphs[&key];
            if g.width > 0 {
                out.push((key, (x + g.a).round()));
            }
            x += g.advance();
        }
        out
    }

    /// Перенос по словам в ширину `max_w` (явные `\n` тоже рвут строку).
    pub fn wrap(&self, text: &str, max_w: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for para in text.split('\n') {
            let mut line = String::new();
            for word in para.split(' ') {
                let cand = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if !line.is_empty() && self.measure(&cand) > max_w {
                    lines.push(std::mem::take(&mut line));
                    line = word.to_owned();
                } else {
                    line = cand;
                }
            }
            lines.push(line);
        }
        lines
    }

    /// Места глифов в атласе шириной `max_width`: `[x, y, w, h]` по символам.
    pub fn atlas_rects(&self, max_width: u32) -> BTreeMap<char, [u32; 4]> {
        let h = self.height;
        let pad = 1;
        let (mut x, mut y) = (0u32, 0u32);
        let mut rects = BTreeMap::new();
        for (&ch, g) in &self.glyphs {
            if g.width == 0 {
                continue;
            }
            if x + g.width + pad > max_width {
                x = 0;
                y += h + pad;
            }
            rects.insert(ch, [x, y, g.width, h]);
            x += g.width + pad;
        }
        rects
    }

    /// Атлас всех глифов: (ширина, высота, RGBA, прямоугольники `[x, y, w, h]` по символам).
    /// Белый цвет, альфа = покрытие (0..252 → 0..255); цвет текста задаёт спрайт.
    pub fn build_atlas(&self, max_width: u32) -> FontAtlas {
        let h = self.height;
        let rects = self.atlas_rects(max_width);
        let bottom = rects.values().map(|r| r[1] + r[3]).max().unwrap_or(0);
        let height = (bottom + 1).next_power_of_two();
        let mut rgba = vec![0u8; (max_width * height * 4) as usize];
        for (ch, r) in &rects {
            let g = &self.glyphs[ch];
            for gy in 0..h {
                for gx in 0..g.width {
                    let cov = self.coverage[g.offset + (gy * g.width + gx) as usize] as u32;
                    let a = (cov * 255 / 252).min(255) as u8;
                    let i = (((r[1] + gy) * max_width + r[0] + gx) * 4) as usize;
                    rgba[i..i + 4].copy_from_slice(&[255, 255, 255, a]);
                }
            }
        }
        FontAtlas {
            width: max_width,
            height,
            rgba,
            rects,
        }
    }
}

pub struct FontAtlas {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub rects: BTreeMap<char, [u32; 4]>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Шрифт из двух глифов: 'A' (ширина 2) и '?' (ширина 1), высота 2.
    fn tiny() -> Vec<u8> {
        let mut d = vec![0u8; 0x82 + 16];
        d[..4].copy_from_slice(b"tnof");
        d[4..8].copy_from_slice(&2u32.to_le_bytes());
        d[8..12].copy_from_slice(&1u32.to_le_bytes());
        d[0x0c..0x0e].copy_from_slice(&2u16.to_le_bytes());
        d[0x0e..0x10].copy_from_slice(&2u16.to_le_bytes());
        for (i, c) in "Tiny".encode_utf16().enumerate() {
            d[0x10 + i * 2..0x12 + i * 2].copy_from_slice(&c.to_le_bytes());
        }
        d[0x76..0x78].copy_from_slice(&2u16.to_le_bytes());
        let g_a = d.len();
        let glyph = |a: f32, b: f32, c: f32, cov: &[u8], d: &mut Vec<u8>| {
            d.extend_from_slice(&a.to_le_bytes());
            d.extend_from_slice(&b.to_le_bytes());
            d.extend_from_slice(&c.to_le_bytes());
            d.extend_from_slice(cov);
        };
        glyph(1.0, 2.0, 1.0, &[252, 0, 0, 252], &mut d);
        let g_q = d.len();
        glyph(0.0, 1.0, 0.0, &[28, 28], &mut d);
        // диапазоны: 'A'..'B' и '?'..'@'
        d[0x82..0x84].copy_from_slice(&(b'A' as u16).to_le_bytes());
        d[0x84..0x86].copy_from_slice(&(b'B' as u16).to_le_bytes());
        d[0x86..0x8a].copy_from_slice(&(g_a as u32).to_le_bytes());
        d[0x8a..0x8c].copy_from_slice(&(b'?' as u16).to_le_bytes());
        d[0x8c..0x8e].copy_from_slice(&(b'@' as u16).to_le_bytes());
        d[0x8e..0x92].copy_from_slice(&(g_q as u32).to_le_bytes());
        d
    }

    #[test]
    fn parses_glyphs_measures_and_falls_back() {
        let f = BftFont::parse(&tiny()).unwrap();
        assert_eq!(f.face, "Tiny");
        assert_eq!(f.height, 2);
        assert_eq!(f.glyphs.len(), 2);
        assert_eq!(f.measure("AA"), 8.0);
        assert_eq!(f.measure("Я"), 1.0, "нет глифа — '?'");
        assert_eq!(f.layout("AA"), vec![('A', 1.0), ('A', 5.0)]);
        let atlas = f.build_atlas(16);
        let [x, y, w, h] = atlas.rects[&'A'];
        assert_eq!((w, h), (2, 2));
        let px = |xx: u32, yy: u32| atlas.rgba[(((y + yy) * 16 + x + xx) * 4 + 3) as usize];
        assert_eq!((px(0, 0), px(1, 0), px(1, 1)), (255, 0, 255));
        assert!(BftFont::parse(b"nope").is_err());
        assert!(BftFont::parse(&tiny()[..0x90]).is_err());
    }

    #[test]
    fn wraps_words() {
        let f = BftFont::parse(&tiny()).unwrap();
        // 'A' = 4 px, ' ' → '?' = 1 px
        assert_eq!(f.wrap("AA AA AA", 9.0), vec!["AA", "AA", "AA"]);
        assert_eq!(f.wrap("A A\nA", 100.0), vec!["A A", "A"]);
    }
}
