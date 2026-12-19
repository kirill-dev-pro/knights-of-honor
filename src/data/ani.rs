//! Курсоры Windows (Q25): анимированный `.ani` (RIFF `ACON`), его кадры `.cur` и старый `hand.bmp`.
//!
//! * `.ani` — RIFF-контейнер `ACON`: `anih` (36 байт: размер, кадров, шагов, cx, cy, бит, планов,
//!   `jifRate` — длительность шага в 1/60 с, флаги `AF_ICON = 1`, `AF_SEQUENCE = 2`), необязательные
//!   `rate` (длительность каждого шага) и `seq ` (номер кадра на шаге), список `LIST fram` из `icon`.
//! * `icon` — целый файл `.cur` (ICONDIR тип 2, у записи — горячая точка) или `.ico` (тип 1, точка 0,0);
//!   картинка — DIB `BITMAPINFOHEADER` высотой ×2: XOR-растр (1/4/8/24/32 бит, снизу вверх) и маска AND
//!   (1 бит, строки по 4 байта). Прозрачен пиксель с битом AND = 1; у 32-битного — альфа, если она есть.
//! * Все 14 курсоров репака — 32×32, 24 бит, `jifRate = 10` (≈167 мс), горячая точка (0, 0); 1–4 кадра.
//! * `hand.bmp` — 15-й курсор: 24-битный BMP без альфы, фон 128,128,128 — ключ прозрачности.
//!
//! Без Bevy: на выходе RGBA-кадры; картинки движка из них строит `game::cursor`.

/// Кадр курсора: RGBA, строки сверху вниз.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorFrame {
    pub width: u32,
    pub height: u32,
    /// Горячая точка (пиксели от левого верхнего угла).
    pub hotspot: (u16, u16),
    pub rgba: Vec<u8>,
}

/// Анимированный курсор: кадры и последовательность шагов с длительностями.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AniCursor {
    pub frames: Vec<CursorFrame>,
    /// Номер кадра на каждом шаге (без `seq ` — по порядку).
    pub seq: Vec<usize>,
    /// Длительность каждого шага, мс (без `rate ` — `jifRate` для всех).
    pub step_ms: Vec<u32>,
}

impl AniCursor {
    /// Кадр на моменте `t_ms` от начала (цикл).
    pub fn frame_at(&self, t_ms: u64) -> usize {
        let total: u64 = self.step_ms.iter().map(|&d| d.max(1) as u64).sum();
        if total == 0 || self.seq.is_empty() {
            return 0;
        }
        let mut t = t_ms % total;
        for (i, &d) in self.step_ms.iter().enumerate() {
            let d = d.max(1) as u64;
            if t < d {
                return self.seq[i];
            }
            t -= d;
        }
        self.seq[self.seq.len() - 1]
    }

    /// Курсор из одного кадра (`hand.bmp`).
    pub fn still(frame: CursorFrame) -> Self {
        Self {
            frames: vec![frame],
            seq: vec![0],
            step_ms: vec![jiffies_ms(10)],
        }
    }
}

/// «Тики» `jifRate` (1/60 с) → мс, округлённо: 10 тиков ≈ 167 мс.
fn jiffies_ms(j: u32) -> u32 {
    ((j as u64 * 1000 + 30) / 60) as u32
}

fn u16_at(b: &[u8], at: usize) -> Result<u16, String> {
    b.get(at..at + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| format!("обрыв на {at}"))
}

fn u32_at(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| format!("обрыв на {at}"))
}

fn i32_at(b: &[u8], at: usize) -> Result<i32, String> {
    u32_at(b, at).map(|v| v as i32)
}

/// Разбор `.ani` (RIFF `ACON`).
pub fn parse_ani(b: &[u8]) -> Result<AniCursor, String> {
    if b.get(0..4) != Some(b"RIFF") || b.get(8..12) != Some(b"ACON") {
        return Err("не RIFF ACON".into());
    }
    let mut frames = Vec::new();
    let mut steps = 0u32;
    let mut rate_j = 10u32;
    let mut seq: Option<Vec<usize>> = None;
    let mut rate: Option<Vec<u32>> = None;
    let end = (u32_at(b, 4)? as usize + 8).min(b.len());
    walk(b, 12, end, &mut |id, body| {
        match id {
            b"anih" => {
                steps = u32_at(body, 8)?;
                rate_j = u32_at(body, 28)?;
            }
            b"seq " => {
                seq = Some(
                    body.as_chunks::<4>()
                        .0
                        .iter()
                        .map(|c| u32::from_le_bytes(*c) as usize)
                        .collect(),
                );
            }
            b"rate" => {
                rate = Some(
                    body.as_chunks::<4>()
                        .0
                        .iter()
                        .map(|c| u32::from_le_bytes(*c))
                        .collect(),
                );
            }
            b"icon" => frames.push(parse_cur(body)?),
            _ => {}
        }
        Ok(())
    })?;
    if frames.is_empty() {
        return Err("нет кадров".into());
    }
    let n = if steps == 0 {
        seq.as_ref().map_or(frames.len(), Vec::len)
    } else {
        steps as usize
    };
    let seq: Vec<usize> = seq
        .unwrap_or_else(|| (0..n).collect())
        .into_iter()
        .take(n)
        .map(|i| i.min(frames.len() - 1))
        .collect();
    let step_ms = (0..seq.len())
        .map(|i| {
            jiffies_ms(
                rate.as_ref()
                    .and_then(|r| r.get(i).copied())
                    .unwrap_or(rate_j),
            )
        })
        .collect();
    Ok(AniCursor {
        frames,
        seq,
        step_ms,
    })
}

/// Обработчик чанка: id и тело.
type ChunkFn<'a> = dyn FnMut(&[u8; 4], &[u8]) -> Result<(), String> + 'a;

/// Обход RIFF-чанков; `LIST` раскрывается (у `LIST` первые 4 байта — тип списка).
fn walk(b: &[u8], mut at: usize, end: usize, f: &mut ChunkFn) -> Result<(), String> {
    while at + 8 <= end {
        let id: [u8; 4] = b[at..at + 4].try_into().expect("4 байта");
        let size = u32_at(b, at + 4)? as usize;
        let body = at + 8;
        let stop = (body + size).min(end);
        if &id == b"LIST" {
            walk(b, body + 4, stop, f)?;
        } else {
            f(&id, &b[body..stop])?;
        }
        at = body + size + (size & 1);
    }
    Ok(())
}

/// Разбор `.cur` / `.ico` — первая картинка каталога.
pub fn parse_cur(b: &[u8]) -> Result<CursorFrame, String> {
    let kind = u16_at(b, 2)?;
    if u16_at(b, 0)? != 0 || !(kind == 1 || kind == 2) || u16_at(b, 4)? == 0 {
        return Err("не ICONDIR".into());
    }
    let hotspot = if kind == 2 {
        (u16_at(b, 10)?, u16_at(b, 12)?)
    } else {
        (0, 0)
    };
    let size = u32_at(b, 14)? as usize;
    let off = u32_at(b, 18)? as usize;
    let dib = b
        .get(off..off + size)
        .or_else(|| b.get(off..))
        .ok_or("картинка за концом")?;
    if dib.starts_with(b"\x89PNG") {
        return Err("PNG-курсоры не поддержаны".into());
    }
    let (width, height, rgba) = decode_dib(dib, true)?;
    Ok(CursorFrame {
        width,
        height,
        hotspot,
        rgba,
    })
}

/// DIB (`BITMAPINFOHEADER` и далее): XOR-растр и, если `with_mask`, маска AND под ним (высота в заголовке ×2).
fn decode_dib(d: &[u8], with_mask: bool) -> Result<(u32, u32, Vec<u8>), String> {
    let hsize = u32_at(d, 0)? as usize;
    let w = i32_at(d, 4)?;
    let h_raw = i32_at(d, 8)?;
    let bpp = u16_at(d, 14)? as usize;
    let compression = u32_at(d, 16)?;
    if compression != 0 {
        return Err(format!("сжатие {compression} не поддержано"));
    }
    if w <= 0 || h_raw == 0 || w > 256 {
        return Err(format!("размер {w}×{h_raw}"));
    }
    let top_down = h_raw < 0;
    let h_all = h_raw.unsigned_abs() as usize;
    let h = if with_mask { h_all / 2 } else { h_all };
    let w = w as usize;
    let colors = match u32_at(d, 32)? as usize {
        0 if bpp <= 8 => 1 << bpp,
        n => n,
    };
    let pal_at = hsize;
    let palette: Vec<[u8; 3]> = if bpp <= 8 {
        (0..colors)
            .map(|i| {
                d.get(pal_at + i * 4..pal_at + i * 4 + 3)
                    .map(|p| [p[2], p[1], p[0]])
                    .ok_or("палитра за концом")
            })
            .collect::<Result<_, _>>()?
    } else {
        vec![]
    };
    let pix_at = pal_at + palette.len() * 4;
    let stride = (w * bpp).div_ceil(32) * 4;
    let mask_at = pix_at + stride * h;
    let mask_stride = w.div_ceil(32) * 4;
    let need = if with_mask {
        mask_at + mask_stride * h
    } else {
        mask_at
    };
    if d.len() < need {
        return Err(format!("растр короче: {} < {need}", d.len()));
    }
    let mut rgba = vec![0u8; w * h * 4];
    let mut any_alpha = false;
    for y in 0..h {
        let src_row = if top_down { y } else { h - 1 - y };
        let row = &d[pix_at + src_row * stride..pix_at + (src_row + 1) * stride];
        for x in 0..w {
            let (rgb, a) = match bpp {
                32 => {
                    let p = &row[x * 4..x * 4 + 4];
                    ([p[2], p[1], p[0]], p[3])
                }
                24 => {
                    let p = &row[x * 3..x * 3 + 3];
                    ([p[2], p[1], p[0]], 255)
                }
                1 | 4 | 8 => {
                    let bit = x * bpp;
                    let byte = row[bit / 8];
                    let shift = 8 - bpp - bit % 8;
                    let i = (byte >> shift) as usize & ((1 << bpp) - 1);
                    (*palette.get(i).ok_or("индекс вне палитры")?, 255)
                }
                _ => return Err(format!("{bpp} бит не поддержано")),
            };
            any_alpha |= bpp == 32 && a != 0;
            let o = (y * w + x) * 4;
            rgba[o..o + 3].copy_from_slice(&rgb);
            rgba[o + 3] = if bpp == 32 { a } else { 255 };
        }
    }
    if with_mask {
        for y in 0..h {
            let src_row = if top_down { y } else { h - 1 - y };
            let row = &d[mask_at + src_row * mask_stride..mask_at + (src_row + 1) * mask_stride];
            for x in 0..w {
                let transparent = row[x / 8] >> (7 - x % 8) & 1 == 1;
                let o = (y * w + x) * 4;
                if bpp != 32 || !any_alpha {
                    rgba[o + 3] = if transparent { 0 } else { 255 };
                }
                if transparent {
                    // инверсия экрана (XOR при AND = 1) в вебе не повторить — такие пиксели прозрачны
                    rgba[o..o + 3].copy_from_slice(&[0, 0, 0]);
                }
            }
        }
    }
    Ok((w as u32, h as u32, rgba))
}

/// Обычный BMP-файл курсора (`hand.bmp`): пиксели цвета `key` прозрачны, горячая точка (0, 0).
pub fn parse_bmp_keyed(b: &[u8], key: [u8; 3]) -> Result<CursorFrame, String> {
    if b.get(0..2) != Some(b"BM") {
        return Err("не BMP".into());
    }
    let off = u32_at(b, 10)? as usize;
    let dib = b.get(14..).ok_or("обрыв")?;
    let hsize = u32_at(dib, 0)? as usize;
    // растр у BMP по смещению из файлового заголовка: склеиваем заголовок DIB с ним
    let mut joined = dib[..hsize.min(dib.len())].to_vec();
    let pal_len = off.saturating_sub(14 + hsize);
    joined.extend_from_slice(b.get(14 + hsize..14 + hsize + pal_len).unwrap_or_default());
    joined.extend_from_slice(b.get(off..).ok_or("растр за концом")?);
    let (width, height, mut rgba) = decode_dib(&joined, false)?;
    for px in rgba.as_chunks_mut::<4>().0 {
        if px[..3] == key {
            px.copy_from_slice(&[0, 0, 0, 0]);
        }
    }
    Ok(CursorFrame {
        width,
        height,
        hotspot: (0, 0),
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `.cur` 2×2, 24 бит: левый верхний красный, правый верхний прозрачный (AND), низ — синий/зелёный.
    fn tiny_cur(hot: (u16, u16)) -> Vec<u8> {
        let mut dib = vec![];
        for v in [40u32, 2, 4] {
            dib.extend_from_slice(&v.to_le_bytes());
        }
        dib.extend_from_slice(&1u16.to_le_bytes());
        dib.extend_from_slice(&24u16.to_le_bytes());
        dib.extend_from_slice(&[0; 24]);
        // XOR снизу вверх, строка 2×3 = 6 байт → до 8
        dib.extend_from_slice(&[255, 0, 0, 0, 255, 0, 0, 0]); // низ: синий, зелёный (BGR)
        dib.extend_from_slice(&[0, 0, 255, 9, 9, 9, 0, 0]); // верх: красный, мусор
        // AND снизу вверх, строка по 4 байта
        dib.extend_from_slice(&[0x00, 0, 0, 0]);
        dib.extend_from_slice(&[0x40, 0, 0, 0]); // верх: второй пиксель прозрачен
        let mut f = vec![0, 0, 2, 0, 1, 0];
        f.extend_from_slice(&[2, 2, 0, 0]);
        f.extend_from_slice(&hot.0.to_le_bytes());
        f.extend_from_slice(&hot.1.to_le_bytes());
        f.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        f.extend_from_slice(&22u32.to_le_bytes());
        f.extend_from_slice(&dib);
        f
    }

    fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut c = id.to_vec();
        c.extend_from_slice(&(body.len() as u32).to_le_bytes());
        c.extend_from_slice(body);
        if body.len() % 2 == 1 {
            c.push(0);
        }
        c
    }

    fn tiny_ani(rate: Option<&[u32]>) -> Vec<u8> {
        let mut anih = vec![];
        for v in [36u32, 2, 3, 2, 2, 24, 1, 10, 3] {
            anih.extend_from_slice(&v.to_le_bytes());
        }
        let mut body = b"ACON".to_vec();
        body.extend(chunk(b"anih", &anih));
        let seq: Vec<u8> = [0u32, 1, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        body.extend(chunk(b"seq ", &seq));
        if let Some(r) = rate {
            let r: Vec<u8> = r.iter().flat_map(|v| v.to_le_bytes()).collect();
            body.extend(chunk(b"rate", &r));
        }
        let mut fram = b"fram".to_vec();
        fram.extend(chunk(b"icon", &tiny_cur((1, 0))));
        fram.extend(chunk(b"icon", &tiny_cur((0, 1))));
        body.extend(chunk(b"LIST", &fram));
        chunk(b"RIFF", &body)
    }

    #[test]
    fn cur_mask_and_rows() {
        let f = parse_cur(&tiny_cur((1, 0))).unwrap();
        assert_eq!((f.width, f.height, f.hotspot), (2, 2, (1, 0)));
        assert_eq!(&f.rgba[0..4], &[255, 0, 0, 255]); // верх-лево: красный
        assert_eq!(f.rgba[7], 0); // верх-право: AND → прозрачный
        assert_eq!(&f.rgba[8..12], &[0, 0, 255, 255]); // низ-лево: синий
        assert_eq!(&f.rgba[12..16], &[0, 255, 0, 255]);
    }

    #[test]
    fn ani_sequence_and_rates() {
        let a = parse_ani(&tiny_ani(None)).unwrap();
        assert_eq!(a.frames.len(), 2);
        assert_eq!(a.seq, vec![0, 1, 0]);
        assert_eq!(a.step_ms, vec![167, 167, 167]);
        assert_eq!(a.frames[1].hotspot, (0, 1));
        assert_eq!(a.frame_at(0), 0);
        assert_eq!(a.frame_at(170), 1);
        assert_eq!(a.frame_at(340), 0);
        assert_eq!(a.frame_at(501), 0); // цикл
        let r = parse_ani(&tiny_ani(Some(&[6, 30, 6]))).unwrap();
        assert_eq!(r.step_ms, vec![100, 500, 100]);
        assert_eq!(r.frame_at(550), 1);
        assert_eq!(r.frame_at(650), 0);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_ani(b"RIFF\0\0\0\0WAVE").is_err());
        assert!(parse_cur(&[0, 0, 3, 0, 1, 0]).is_err());
        assert!(parse_bmp_keyed(b"XX", [0; 3]).is_err());
    }

    fn asset(rel: &str) -> Vec<u8> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("web/assets/cursors")
            .join(rel);
        std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
    }

    /// Все 14 курсоров репака: 32×32, горячая точка (0, 0), ≈167 мс на шаг, кадров 1/2/4.
    #[test]
    fn repack_cursors_decode() {
        for (name, n) in [
            ("def", 1),
            ("hand", 1),
            ("hand-anim", 2),
            ("sword", 2),
            ("arrows", 2),
            ("siege", 2),
            ("assault", 2),
            ("plunder", 2),
            ("camp", 2),
            ("deploy", 2),
            ("diplo", 2),
            ("ladders", 2),
            ("climb", 2),
            ("wait", 4),
        ] {
            let a =
                parse_ani(&asset(&format!("{name}.ani"))).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(a.frames.len(), n, "{name}");
            assert_eq!(a.seq.len(), n, "{name}");
            assert!(a.step_ms.iter().all(|&d| d == 167), "{name}");
            for f in &a.frames {
                assert_eq!((f.width, f.height, f.hotspot), (32, 32, (0, 0)), "{name}");
                let opaque = f
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[3] == 255)
                    .count();
                // картинка есть, но не весь квадрат: маска AND режет фон
                assert!(opaque > 60 && opaque < 32 * 32 - 100, "{name}: {opaque}");
            }
        }
        let hand = parse_bmp_keyed(&asset("hand.bmp"), [128, 128, 128]).unwrap();
        assert_eq!((hand.width, hand.height), (32, 32));
        assert_eq!(hand.rgba[3], 0); // угол — фон-ключ
        assert!(
            hand.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] == 255)
                .count()
                > 100
        );
    }
}
