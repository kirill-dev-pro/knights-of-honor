//! Операции над RGBA-картинками на CPU для подготовки текстур стратегической карты:
//! мипы, слои массивов текстур, вырезка из атласов, перекраска в цвета государства (`colorization`).
//! Без Bevy — данные потом кладутся в `Image` (см. `game::strat`).

/// RGBA8, строка за строкой.
#[derive(Debug, Clone, PartialEq)]
pub struct Rgba {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

impl Rgba {
    pub fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            data: vec![0; (w * h * 4) as usize],
        }
    }

    pub fn from_raw(w: u32, h: u32, data: Vec<u8>) -> Result<Self, String> {
        if data.len() != (w * h * 4) as usize {
            return Err(format!(
                "картинка {w}×{h}: {} байт вместо {}",
                data.len(),
                w * h * 4
            ));
        }
        Ok(Self { w, h, data })
    }

    pub fn px(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.w + x) * 4) as usize;
        [
            self.data[i],
            self.data[i + 1],
            self.data[i + 2],
            self.data[i + 3],
        ]
    }

    fn set(&mut self, x: u32, y: u32, p: [u8; 4]) {
        let i = ((y * self.w + x) * 4) as usize;
        self.data[i..i + 4].copy_from_slice(&p);
    }

    /// Прямоугольник `[x, y, w, h]` (за краем — прозрачно).
    pub fn crop(&self, x: u32, y: u32, w: u32, h: u32) -> Rgba {
        let mut out = Rgba::new(w, h);
        for j in 0..h {
            let sy = y + j;
            if sy >= self.h {
                break;
            }
            let cw = w.min(self.w.saturating_sub(x));
            if cw == 0 {
                break;
            }
            let src = ((sy * self.w + x) * 4) as usize;
            let dst = ((j * w) * 4) as usize;
            out.data[dst..dst + (cw * 4) as usize]
                .copy_from_slice(&self.data[src..src + (cw * 4) as usize]);
        }
        out
    }

    /// Копия `src` в точку `(x, y)` без смешивания (за краем — обрезается).
    pub fn paste(&mut self, src: &Rgba, x: i32, y: i32) {
        for j in 0..src.h as i32 {
            for i in 0..src.w as i32 {
                let (dx, dy) = (x + i, y + j);
                if dx >= 0 && dy >= 0 && (dx as u32) < self.w && (dy as u32) < self.h {
                    self.set(dx as u32, dy as u32, src.px(i as u32, j as u32));
                }
            }
        }
    }

    /// Наложение `src` поверх (альфа-смешивание «over»).
    pub fn blend(&mut self, src: &Rgba, x: i32, y: i32) {
        for j in 0..src.h as i32 {
            for i in 0..src.w as i32 {
                let (dx, dy) = (x + i, y + j);
                if dx < 0 || dy < 0 || dx as u32 >= self.w || dy as u32 >= self.h {
                    continue;
                }
                let s = src.px(i as u32, j as u32);
                if s[3] == 0 {
                    continue;
                }
                let d = self.px(dx as u32, dy as u32);
                let sa = s[3] as u32;
                let da = d[3] as u32 * (255 - sa) / 255;
                let a = sa + da;
                let mut o = [0u8; 4];
                for c in 0..3 {
                    o[c] = ((s[c] as u32 * sa + d[c] as u32 * da) / a.max(1)) as u8;
                }
                o[3] = a as u8;
                self.set(dx as u32, dy as u32, o);
            }
        }
    }

    /// Повтор плиткой до `w × h`.
    pub fn tile(&self, w: u32, h: u32) -> Rgba {
        let mut out = Rgba::new(w, h);
        for y in 0..h {
            for x in 0..w {
                out.set(x, y, self.px(x % self.w, y % self.h));
            }
        }
        out
    }

    /// Билинейное масштабирование (с заворотом по краям — для бесшовных текстур).
    pub fn resample_wrap(&self, w: u32, h: u32) -> Rgba {
        let mut out = Rgba::new(w, h);
        let (sx, sy) = (self.w as f32 / w as f32, self.h as f32 / h as f32);
        for y in 0..h {
            let fy = (y as f32 + 0.5) * sy - 0.5;
            let y0 = fy.floor();
            let ty = fy - y0;
            let y0 = (y0 as i32).rem_euclid(self.h as i32) as u32;
            let y1 = (y0 + 1) % self.h;
            for x in 0..w {
                let fx = (x as f32 + 0.5) * sx - 0.5;
                let x0 = fx.floor();
                let tx = fx - x0;
                let x0 = (x0 as i32).rem_euclid(self.w as i32) as u32;
                let x1 = (x0 + 1) % self.w;
                let (a, b, c, d) = (
                    self.px(x0, y0),
                    self.px(x1, y0),
                    self.px(x0, y1),
                    self.px(x1, y1),
                );
                let mut o = [0u8; 4];
                for k in 0..4 {
                    let top = a[k] as f32 * (1.0 - tx) + b[k] as f32 * tx;
                    let bot = c[k] as f32 * (1.0 - tx) + d[k] as f32 * tx;
                    o[k] = (top * (1.0 - ty) + bot * ty).round() as u8;
                }
                out.set(x, y, o);
            }
        }
        out
    }

    /// Следующий мип: размер `max(1, n >> 1)`, среднее 2 × 2 (цвет взвешен альфой — без тёмных ореолов).
    pub fn half(&self) -> Rgba {
        let (w, h) = ((self.w >> 1).max(1), (self.h >> 1).max(1));
        let mut out = Rgba::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0u32; 4];
                let mut n = 0;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = (x * 2 + dx, y * 2 + dy);
                    if sx < self.w && sy < self.h {
                        let p = self.px(sx, sy);
                        let a = p[3] as u32;
                        for c in 0..3 {
                            acc[c] += p[c] as u32 * a;
                        }
                        acc[3] += a;
                        n += 1;
                    }
                }
                let o = match acc[3] {
                    0 => [0, 0, 0, 0],
                    a => [
                        (acc[0] / a) as u8,
                        (acc[1] / a) as u8,
                        (acc[2] / a) as u8,
                        (a / n) as u8,
                    ],
                };
                out.set(x, y, o);
            }
        }
        out
    }
}

/// Цепочка мипов `levels` уровней (0 — сама картинка).
pub fn mip_chain(img: Rgba, levels: u32) -> Vec<Rgba> {
    let mut v = vec![img];
    for _ in 1..levels.max(1) {
        let next = v.last().unwrap().half();
        v.push(next);
    }
    v
}

/// Текстура в слой массива `w × h` без смены масштаба, если размер укладывается целое число раз
/// (320 × 180 → плитка 2 × 2 в 640 × 360); иначе — ближайший целый повтор с пересчётом
/// (480 × 270 → 640 × 360, 256 × 144 → 320 × 180 × 2 × 2).
pub fn array_layer(img: &Rgba, w: u32, h: u32) -> Rgba {
    if w.is_multiple_of(img.w) && h.is_multiple_of(img.h) && w / img.w == h / img.h {
        return img.tile(w, h);
    }
    let k = ((w as f32 / img.w as f32).round() as u32).max(1);
    img.resample_wrap(w / k, h / k).tile(w, h)
}

/// Данные массива текстур для wgpu (`TextureDataOrder::LayerMajor`): слой 0 (все мипы), слой 1, …
pub fn layer_major(layers: &[Vec<Rgba>]) -> Vec<u8> {
    let mut out = Vec::new();
    for mips in layers {
        for m in mips {
            out.extend_from_slice(&m.data);
        }
    }
    out
}

/// Перекраска в рампу государства по карте веса W (палитра `B, G, R, W` спрайтов с `colorization = 2`):
/// `c' = c·(1 − W) + рампа[яркость(c)]·W` (как `tools/render_art.py`, `Colorizer`).
pub fn recolor(rgb: &Rgba, wmap: &Rgba, ramp: &[[u8; 3]]) -> Rgba {
    let mut out = rgb.clone();
    for (i, p) in out.data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let w = wmap.data[i * 4] as f32 / 255.0;
        if w <= 0.0 || p[3] == 0 {
            continue;
        }
        let lum = (p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114)
            .clamp(0.0, 255.0) as usize;
        let r = ramp[lum.min(ramp.len() - 1)];
        for c in 0..3 {
            p[c] = (p[c] as f32 * (1.0 - w) + r[c] as f32 * w)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Рампы `strat/colorization.png` (16 × 256 RGB/RGBA) → 16 рамп по 256 цветов.
pub fn ramps_from(img: &Rgba) -> Vec<Vec<[u8; 3]>> {
    (0..img.h)
        .map(|y| {
            (0..img.w)
                .map(|x| {
                    let p = img.px(x, y);
                    [p[0], p[1], p[2]]
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, p: [u8; 4]) -> Rgba {
        let mut r = Rgba::new(w, h);
        for c in r.data.as_chunks_mut::<4>().0 {
            *c = p;
        }
        r
    }

    #[test]
    fn crop_paste_tile() {
        let mut a = Rgba::new(4, 4);
        a.paste(&solid(2, 2, [9, 9, 9, 255]), 1, 1);
        assert_eq!(a.px(1, 1), [9, 9, 9, 255]);
        assert_eq!(a.px(0, 0), [0, 0, 0, 0]);
        let c = a.crop(1, 1, 3, 3);
        assert_eq!(c.px(0, 0), [9, 9, 9, 255]);
        assert_eq!(c.px(2, 2), [0, 0, 0, 0]);
        let t = c.tile(6, 6);
        assert_eq!(t.px(3, 3), [9, 9, 9, 255]);
        assert!(Rgba::from_raw(2, 2, vec![0; 15]).is_err());
    }

    #[test]
    fn mips_and_layers() {
        let m = mip_chain(solid(640, 360, [10, 20, 30, 255]), 5);
        let sizes: Vec<_> = m.iter().map(|r| (r.w, r.h)).collect();
        assert_eq!(
            sizes,
            vec![(640, 360), (320, 180), (160, 90), (80, 45), (40, 22)]
        );
        assert_eq!(m[4].px(0, 0), [10, 20, 30, 255]);
        // прозрачное не темнит цвет на мипе
        let mut half = Rgba::new(2, 1);
        half.set(0, 0, [200, 100, 50, 255]);
        assert_eq!(half.half().px(0, 0), [200, 100, 50, 127]);

        let small = solid(320, 180, [1, 2, 3, 255]);
        assert_eq!(array_layer(&small, 640, 360).w, 640);
        let odd = solid(480, 270, [5, 5, 5, 255]);
        let l = array_layer(&odd, 640, 360);
        assert_eq!((l.w, l.h, l.px(639, 359)), (640, 360, [5, 5, 5, 255]));
        let shore = solid(256, 144, [7, 7, 7, 255]);
        assert_eq!(array_layer(&shore, 640, 360).px(400, 300), [7, 7, 7, 255]);
        let data = layer_major(&[mip_chain(small.clone(), 2), mip_chain(small, 2)]);
        assert_eq!(data.len(), 2 * (320 * 180 + 160 * 90) * 4);
    }

    #[test]
    fn recolor_by_weight() {
        let ramp: Vec<[u8; 3]> = (0..256).map(|_| [255, 0, 0]).collect();
        let img = solid(2, 1, [100, 100, 100, 255]);
        let mut w = Rgba::new(2, 1);
        w.set(1, 0, [255, 255, 255, 255]);
        let r = recolor(&img, &w, &ramp);
        assert_eq!(r.px(0, 0), [100, 100, 100, 255]); // W = 0 — без изменений
        assert_eq!(r.px(1, 0), [255, 0, 0, 255]); // W = 1 — цвет рампы
    }

    #[test]
    fn blend_over() {
        let mut d = solid(1, 1, [0, 0, 255, 255]);
        d.blend(&solid(1, 1, [255, 0, 0, 128]), 0, 0);
        let p = d.px(0, 0);
        assert!(p[0] > 120 && p[2] > 120 && p[3] == 255, "{p:?}");
    }
}
